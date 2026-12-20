import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/foundation.dart';

import '../../bridge.dart';
import '../localization/app_strings.dart';
import 'platform_service.dart';

/// Returns the ordered release API endpoints supplied by the shared core.
typedef UpdateApiUrls = List<String> Function();

/// Expands a pinned download URL into ordered fallback endpoints via Rust.
typedef UpdateDownloadUrls = List<String> Function(String downloadUrl);

const List<Duration> _apiAttemptBudgets = <Duration>[
  Duration(seconds: 5),
  Duration(seconds: 6),
  Duration(seconds: 6),
  Duration(seconds: 10),
];

/// Parses a release payload with the shared Rust rule and compares versions.
///
/// The callback is `AppBridge.selectUpdate` in production; an invalid payload
/// throws and is reported as a failed check instead of being guessed here.
typedef SelectUpdate =
    ({String version, String downloadUrl})? Function(
      String currentVersion,
      String releaseJson,
    );

/// Outcome of one update check.
enum UpdateCheckOutcome { updateAvailable, upToDate, networkFailed, failed }

/// Lifecycle phase of an in-app background APK update download.
enum UpdateDownloadPhase {
  idle,
  downloading,
  verifying,
  permissionRequired,
  ready,
  installing,
  failed,
}

/// Result of one update check.
@immutable
class UpdateCheckResult {
  const UpdateCheckResult._({
    required this.outcome,
    this.version = '',
    this.downloadUrl = '',
    this.expectedSha256,
    this.expectedSize,
    this.error = '',
  });

  factory UpdateCheckResult.updateAvailable({
    required String version,
    required String downloadUrl,
    String? expectedSha256,
    int? expectedSize,
  }) => UpdateCheckResult._(
    outcome: UpdateCheckOutcome.updateAvailable,
    version: version,
    downloadUrl: downloadUrl,
    expectedSha256: expectedSha256,
    expectedSize: expectedSize,
  );

  factory UpdateCheckResult.upToDate() =>
      const UpdateCheckResult._(outcome: UpdateCheckOutcome.upToDate);

  factory UpdateCheckResult.networkFailed(String error) => UpdateCheckResult._(
    outcome: UpdateCheckOutcome.networkFailed,
    error: error,
  );

  factory UpdateCheckResult.failed(String error) =>
      UpdateCheckResult._(outcome: UpdateCheckOutcome.failed, error: error);

  final UpdateCheckOutcome outcome;
  final String version;
  final String downloadUrl;
  final String? expectedSha256;
  final int? expectedSize;
  final String error;

  bool get hasUpdate => outcome == UpdateCheckOutcome.updateAvailable;
}

final RegExp _sha256HexPattern = RegExp(r'^[0-9a-fA-F]{64}$');
final RegExp _sha256HeadingPattern = RegExp(
  r'^#{1,6}[ \t]+SHA-256[ \t]*$',
  caseSensitive: false,
);
final RegExp _markdownHeadingPattern = RegExp(r'^#{1,6}[ \t]+');

String _stripOptionalBackticks(String cell) {
  final trimmed = cell.trim();
  if (trimmed.length >= 2 &&
      trimmed.startsWith('`') &&
      trimmed.endsWith('`')) {
    return trimmed.substring(1, trimmed.length - 1).trim();
  }
  return trimmed;
}

/// Parses the SHA-256 checksum for [expectedName] from the `### SHA-256`
/// Markdown section, matching the shared Rust selector rules.
String? parseReleaseBodySha256(String body, String expectedName) {
  var inSection = false;
  for (final rawLine in body.split('\n')) {
    final line = rawLine.trim();
    if (_sha256HeadingPattern.hasMatch(line)) {
      inSection = true;
      continue;
    }
    if (!inSection) {
      continue;
    }
    if (_markdownHeadingPattern.hasMatch(line)) {
      break;
    }
    if (!line.startsWith('|')) {
      continue;
    }
    final parts = line.split('|');
    if (parts.length < 3) {
      continue;
    }
    final fileCell = _stripOptionalBackticks(parts[1]);
    final hashCell = _stripOptionalBackticks(parts[2]);
    if (fileCell == expectedName && _sha256HexPattern.hasMatch(hashCell)) {
      return hashCell.toLowerCase();
    }
  }
  return null;
}

({String? sha256, int? size}) _extractAndroidAssetIntegrity(
  String releaseJson,
  String version,
) {
  final Object? decoded;
  try {
    decoded = jsonDecode(releaseJson);
  } catch (_) {
    return (sha256: null, size: null);
  }
  if (decoded is! Map) {
    return (sha256: null, size: null);
  }
  final expectedName = 'DVD-Audio-Maker-$version-android-arm64.apk';
  String? apiSha;
  int? size;
  final assets = decoded['assets'];
  if (assets is List) {
    for (final raw in assets) {
      if (raw is! Map) continue;
      if (raw['name'] == expectedName && raw['state'] == 'uploaded') {
        final rawSize = raw['size'];
        if (rawSize is int && rawSize > 0) {
          size = rawSize;
        }
        final rawDigest = raw['digest'];
        if (rawDigest is String && rawDigest.trim().isNotEmpty) {
          var hex = rawDigest.trim();
          if (hex.toLowerCase().startsWith('sha256:')) {
            hex = hex.substring(7).trim();
          }
          if (!_sha256HexPattern.hasMatch(hex)) {
            throw const FormatException('invalid asset sha256 digest');
          }
          apiSha = hex.toLowerCase();
        }
        break;
      }
    }
  }
  String? bodySha;
  final body = decoded['body'];
  if (body is String && body.isNotEmpty) {
    bodySha = parseReleaseBodySha256(body, expectedName);
  }
  if (apiSha != null && bodySha != null && apiSha != bodySha) {
    throw const FormatException('asset sha256 digest mismatch');
  }
  return (sha256: apiSha ?? bodySha, size: size);
}

/// Startup/manual Android update check and background APK download coordinator.
///
/// This service is intentionally independent of the production task flow: it
/// reads the installed version, fetches the fixed HTTPS release API and lets
/// the shared Rust rule decide whether a newer version exists. When the user
/// initiates an update, the Android shell downloads and verifies the APK in
/// the background and launches the system package installer.
class UpdateService extends ChangeNotifier {
  UpdateService({
    required this._platform,
    required this._updateApiUrls,
    required this._selectUpdate,
    this._updateDownloadUrls,
    HttpClient Function()? clientFactory,
    this.connectTimeout = const Duration(seconds: 6),
    this.totalTimeout = const Duration(seconds: 28),
    this.maxResponseBytes = 1024 * 1024,
  }) : _clientFactory = clientFactory ?? (() => HttpClient()) {
    _platform.onUpdateDownloadProgress = _handleDownloadEvent;
    unawaited(syncNativeDownloadState());
  }

  /// Production wiring: endpoint lists and selection come from the shared bridge.
  factory UpdateService.forCurrentApp(PlatformService platform) {
    return UpdateService(
      platform: platform,
      updateApiUrls: AppBridge.updateReleaseApiUrls,
      selectUpdate: AppBridge.selectUpdate,
      updateDownloadUrls: AppBridge.updateDownloadUrls,
    );
  }

  final PlatformService _platform;
  final UpdateApiUrls _updateApiUrls;
  final SelectUpdate _selectUpdate;
  final UpdateDownloadUrls? _updateDownloadUrls;
  final HttpClient Function() _clientFactory;
  final Duration connectTimeout;
  final Duration totalTimeout;
  final int maxResponseBytes;

  Future<UpdateCheckResult>? _inFlight;
  UpdateCheckResult? _lastResult;
  AppVersion? _appVersion;
  String? _currentVersion;
  bool _isChecking = false;
  String? _postedVersion;
  int _manualEpoch = 0;
  bool _disposed = false;
  String? _noticeVersion;
  String? _noticeDownloadUrl;
  UpdateCheckResult? _noticeResult;
  UpdateDownloadPhase _downloadPhase = UpdateDownloadPhase.idle;
  String? _downloadVersion;
  String? _downloadUrl;
  String? _downloadSha256;
  int? _downloadExpectedSize;
  int _downloadedBytes = 0;
  int _totalBytes = -1;
  String _downloadError = '';

  bool get isChecking => _isChecking;
  UpdateCheckResult? get lastResult => _lastResult;
  AppVersion? get appVersion => _appVersion;
  String? get currentVersion => _currentVersion;

  /// True when an available update could not be posted as a system
  /// notification (permission disabled, channel blocked or no plugin) and the
  /// app should show its own clickable notice instead.
  bool get inAppNotice => _noticeVersion != null;
  String? get noticeVersion => _noticeVersion;
  String? get noticeDownloadUrl => _noticeDownloadUrl;

  UpdateDownloadPhase get downloadPhase => _downloadPhase;
  bool get isDownloading =>
      _downloadPhase == UpdateDownloadPhase.downloading ||
      _downloadPhase == UpdateDownloadPhase.verifying;
  bool get hasDownloadBanner => _downloadPhase != UpdateDownloadPhase.idle;
  String? get downloadVersion => _downloadVersion;
  int get downloadedBytes => _downloadedBytes;
  int get totalBytes => _totalBytes;
  double? get downloadProgress => _totalBytes > 0
      ? (_downloadedBytes / _totalBytes).clamp(0.0, 1.0)
      : null;
  String get downloadError => _downloadError;

  /// Reads the installed versionName (comparison is done on versionName).
  Future<String?> loadCurrentVersion() async {
    if (_currentVersion != null) {
      return _currentVersion;
    }
    try {
      final version = await _platform.appVersion().timeout(connectTimeout);
      _appVersion = version;
      _currentVersion = version?.version;
    } catch (_) {
      _currentVersion = null;
    }
    return _currentVersion;
  }

  /// Startup check: silent when there is no update or the check fails.
  Future<void> autoCheck(AppStrings strings) async {
    await syncNativeDownloadState();
    final epoch = _manualEpoch;
    // A manual check or an already-active/ready download owns the UI state.
    if (_disposed || epoch != 0 || _downloadPhase != UpdateDownloadPhase.idle) {
      return;
    }
    final result = await check(manual: false);
    if (_disposed ||
        !result.hasUpdate ||
        _downloadPhase != UpdateDownloadPhase.idle) {
      return;
    }
    // A manual check reused this request and shows its own dialog; never post
    // the automatic system notification in that case.
    if (_manualEpoch != epoch) {
      return;
    }
    await _notifyAvailableUpdate(result, strings, epoch);
  }

  /// Synchronizes with any in-progress or completed native update download
  /// (e.g. cold-start from a notification tap or after activity recreation).
  Future<void> syncNativeDownloadState() async {
    try {
      final snapshot = await _platform.getUpdateDownloadState();
      if (snapshot != null && snapshot.state != 'idle') {
        _handleDownloadEvent(snapshot);
      }
    } catch (_) {
      // Missing plugin or unit test stub.
    }
  }

  /// Runs one update check. Concurrent callers share the same in-flight check.
  Future<UpdateCheckResult> check({required bool manual}) {
    if (manual) {
      _manualEpoch++;
      unawaited(_clearUpdateNotification());
    }
    final running = _inFlight;
    if (running != null) {
      return running;
    }
    _isChecking = true;
    final future = _run();
    _inFlight = future;
    _notify();
    future.then<void>(
      (_) {
        if (identical(_inFlight, future)) {
          _inFlight = null;
          _isChecking = false;
          _notify();
        }
      },
      onError: (Object _, StackTrace _) {
        if (identical(_inFlight, future)) {
          _inFlight = null;
          _isChecking = false;
          _notify();
        }
      },
    );
    return future;
  }

  @override
  void dispose() {
    _disposed = true;
    if (_platform.onUpdateDownloadProgress == _handleDownloadEvent) {
      _platform.onUpdateDownloadProgress = null;
    }
    super.dispose();
  }

  /// Never notifies listeners after the service was disposed (page closed or
  /// app teardown); in-flight checks may finish after that.
  void _notify() {
    if (!_disposed) {
      notifyListeners();
    }
  }

  List<String>? _resolveDownloadUrls(String url) {
    final List<String> candidates;
    try {
      candidates = _updateDownloadUrls?.call(url) ?? <String>[url];
    } catch (_) {
      return null;
    }
    final cleaned = <String>[];
    for (final raw in candidates) {
      final candidate = raw.trim();
      final uri = Uri.tryParse(candidate);
      if (uri == null || uri.scheme != 'https' || uri.host.isEmpty) {
        return null;
      }
      if (!cleaned.contains(candidate)) {
        cleaned.add(candidate);
      }
    }
    return cleaned.isEmpty ? null : cleaned;
  }

  /// Starts an in-app background APK download and launches the Android package
  /// installer once verified.
  Future<bool> startDownload(
    UpdateCheckResult result,
    AppStrings strings,
  ) async {
    final url = result.downloadUrl.trim();
    final version = result.version.trim();
    final sha256 = result.expectedSha256?.trim().toLowerCase();
    if (url.isEmpty ||
        version.isEmpty ||
        sha256 == null ||
        !_sha256HexPattern.hasMatch(sha256)) {
      _downloadVersion = version.isNotEmpty ? version : _downloadVersion;
      _downloadPhase = UpdateDownloadPhase.failed;
      _downloadError = 'missing release SHA-256 checksum';
      _notify();
      return false;
    }
    final candidateUrls = _resolveDownloadUrls(url);
    if (candidateUrls == null) {
      _downloadVersion = version;
      _downloadPhase = UpdateDownloadPhase.failed;
      _downloadError = 'invalid download URL';
      _notify();
      return false;
    }
    _downloadVersion = version;
    _downloadUrl = url;
    _downloadSha256 = sha256;
    _downloadExpectedSize = result.expectedSize;
    _downloadedBytes = 0;
    _totalBytes = result.expectedSize ?? -1;
    _downloadError = '';
    try {
      final started = await _platform.startUpdateDownload(
        url: url,
        version: version,
        candidateUrls: candidateUrls,
        expectedSha256: sha256,
        expectedSize: result.expectedSize,
        notificationTitle: strings.updateDownloading(version),
        verifyingText: strings.updateVerifying(version),
        readyTitle: strings.updateReadyTitle,
        readyText: strings.updateReadyText(version),
      );
      if (started) {
        _noticeVersion = null;
        _noticeDownloadUrl = null;
        _noticeResult = null;
        _downloadPhase = UpdateDownloadPhase.downloading;
        _notify();
        return true;
      }
      _downloadPhase = UpdateDownloadPhase.failed;
      _downloadError = 'download could not start';
      _notify();
      return false;
    } catch (error) {
      _downloadPhase = UpdateDownloadPhase.failed;
      _downloadError = error.toString();
      _notify();
      return false;
    }
  }

  /// Starts downloading the update currently shown in the in-app notice.
  Future<bool> startNoticeDownload(AppStrings strings) async {
    final notice = _noticeResult;
    if (notice != null) {
      return startDownload(notice, strings);
    }
    final version = _noticeVersion;
    final url = _noticeDownloadUrl;
    if (version == null || url == null) {
      return false;
    }
    return startDownload(
      UpdateCheckResult.updateAvailable(version: version, downloadUrl: url),
      strings,
    );
  }

  /// Retries the last failed update download (including notification-originated
  /// downloads retained on the native side).
  Future<bool> retryDownload(AppStrings strings) async {
    final version = _downloadVersion;
    final url = _downloadUrl;
    if (version != null && url != null && _downloadSha256 != null) {
      return startDownload(
        UpdateCheckResult.updateAvailable(
          version: version,
          downloadUrl: url,
          expectedSha256: _downloadSha256,
          expectedSize: _downloadExpectedSize,
        ),
        strings,
      );
    }
    try {
      final started = await _platform.retryUpdateDownload();
      if (started) {
        _downloadPhase = UpdateDownloadPhase.downloading;
        _downloadError = '';
        _notify();
        return true;
      }
    } catch (_) {
      // Fall through to failure state.
    }
    _downloadPhase = UpdateDownloadPhase.failed;
    _notify();
    return false;
  }

  /// Cancels an active background APK download.
  Future<void> cancelDownload() async {
    try {
      await _platform.cancelUpdateDownload();
    } catch (_) {
      // Best-effort cancellation.
    }
    _downloadPhase = UpdateDownloadPhase.idle;
    _downloadedBytes = 0;
    _totalBytes = -1;
    _downloadError = '';
    _notify();
  }

  /// Launches the Android package installer for the verified downloaded APK.
  Future<bool> installDownloadedUpdate() async {
    try {
      return await _platform.installDownloadedUpdate();
    } catch (_) {
      return false;
    }
  }

  /// Dismisses a non-active download status banner (ready/permission/failed).
  void dismissDownloadBanner() {
    if (isDownloading || _downloadPhase == UpdateDownloadPhase.idle) {
      return;
    }
    _downloadPhase = UpdateDownloadPhase.idle;
    _downloadError = '';
    unawaited(_platform.clearUpdateDownloadState());
    _notify();
  }

  void _handleDownloadEvent(UpdateDownloadEvent event) {
    if (_disposed) {
      return;
    }
    if (event.version.isNotEmpty) {
      _downloadVersion = event.version;
    }
    if (event.downloaded >= 0) {
      _downloadedBytes = event.downloaded;
    }
    if (event.total > 0) {
      _totalBytes = event.total;
    }
    _downloadError = event.error;
    switch (event.state) {
      case 'downloading':
        _noticeVersion = null;
        _noticeDownloadUrl = null;
        _noticeResult = null;
        _downloadPhase = UpdateDownloadPhase.downloading;
      case 'verifying':
        _downloadPhase = UpdateDownloadPhase.verifying;
      case 'permission_required':
        _downloadPhase = UpdateDownloadPhase.permissionRequired;
      case 'ready':
        _downloadPhase = UpdateDownloadPhase.ready;
      case 'installing':
        _downloadPhase = UpdateDownloadPhase.installing;
      case 'cancelled':
        _downloadPhase = UpdateDownloadPhase.idle;
        _downloadedBytes = 0;
        _totalBytes = -1;
        _downloadError = '';
      case 'failed':
        _downloadPhase = UpdateDownloadPhase.failed;
      default:
        return;
    }
    _notify();
  }

  /// Opens the download URL through the Android ACTION_VIEW adapter.
  Future<bool> openDownload(String url) async {
    try {
      return await _platform.openUpdateUrl(url);
    } catch (_) {
      return false;
    }
  }

  /// Clears the in-app notice after the user dismisses or opens it.
  void dismissInAppNotice() {
    if (_noticeVersion == null) {
      return;
    }
    _noticeVersion = null;
    _noticeDownloadUrl = null;
    _noticeResult = null;
    _notify();
  }

  Future<UpdateCheckResult> _run() async {
    // The whole check (including the fixed-API/provider callbacks) is guarded:
    // an unexpected exception is still just a silent failed check for callers.
    UpdateCheckResult result;
    try {
      result = await _performCheck();
    } catch (error) {
      result = UpdateCheckResult.failed(error.toString());
    }
    _lastResult = result;
    if (_disposed) {
      return result;
    }
    if (result.outcome == UpdateCheckOutcome.upToDate) {
      // Only a definitive "no update" clears a previously posted notice; a
      // transient network failure stays silent and keeps the existing state.
      await _clearUpdateNotification();
    }
    _notify();
    return result;
  }

  Future<UpdateCheckResult> _performCheck() async {
    final current = await loadCurrentVersion();
    if (current == null || current.trim().isEmpty) {
      return UpdateCheckResult.failed('installed version unavailable');
    }
    final trimmedCurrent = current.trim();
    final rawCandidates = _updateApiUrls();
    if (rawCandidates.isEmpty) {
      return UpdateCheckResult.failed('invalid release API URL');
    }
    // One overall deadline covers connect, headers and body across all tiers.
    // Each tier also gets its own budget so one stalled endpoint cannot starve
    // the fallback mirrors.
    final elapsed = Stopwatch()..start();
    UpdateCheckResult? lastFailure;
    var allNetworkFailures = true;

    for (var i = 0; i < rawCandidates.length; i++) {
      final rawApi = rawCandidates[i].trim();
      final apiUri = Uri.tryParse(rawApi);
      if (apiUri == null || apiUri.scheme != 'https' || apiUri.host.isEmpty) {
        lastFailure = UpdateCheckResult.failed('invalid release API URL');
        allNetworkFailures = false;
        continue;
      }
      final overallLeft = totalTimeout - elapsed.elapsed;
      if (overallLeft <= Duration.zero) {
        lastFailure = UpdateCheckResult.networkFailed('release API timed out');
        break;
      }
      final tierBudget = i < _apiAttemptBudgets.length
          ? _apiAttemptBudgets[i]
          : _apiAttemptBudgets.last;
      final budget = tierBudget < overallLeft ? tierBudget : overallLeft;
      final attemptDeadline = elapsed.elapsed + budget;
      Duration attemptRemaining() {
        final left = attemptDeadline - elapsed.elapsed;
        final totalLeft = totalTimeout - elapsed.elapsed;
        final effective = left < totalLeft ? left : totalLeft;
        if (effective <= Duration.zero) {
          throw TimeoutException('release check timed out');
        }
        return effective;
      }

      HttpClient? client;
      try {
        client = _clientFactory();
        client.connectionTimeout = connectTimeout < budget
            ? connectTimeout
            : budget;
        final request = await client
            .getUrl(apiUri)
            .timeout(attemptRemaining());
        // A redirect could point at an unexpected host; every API endpoint is
        // fixed, so any redirect falls back instead of being followed.
        request.followRedirects = false;
        request.headers.set(
          HttpHeaders.userAgentHeader,
          'DVD-Audio-Maker-Android/$trimmedCurrent',
        );
        request.headers.set(
          HttpHeaders.acceptHeader,
          'application/vnd.github+json, application/json',
        );
        final response = await request.close().timeout(attemptRemaining());
        // Strictly 200: redirects are disabled and any other status triggers
        // fallback to the next configured endpoint.
        if (response.statusCode != HttpStatus.ok) {
          lastFailure = UpdateCheckResult.failed(
            'release API returned HTTP ${response.statusCode}',
          );
          allNetworkFailures = false;
          continue;
        }
        final declared = response.contentLength;
        if (declared > maxResponseBytes) {
          lastFailure = UpdateCheckResult.failed('release payload too large');
          allNetworkFailures = false;
          continue;
        }
        final bytes = await _readCapped(response).timeout(attemptRemaining());
        final body = utf8.decode(bytes);
        final selected = _selectUpdate(trimmedCurrent, body);
        if (selected == null) {
          return UpdateCheckResult.upToDate();
        }
        final downloadUrl = selected.downloadUrl.trim();
        final downloadUri = Uri.tryParse(downloadUrl);
        if (downloadUri == null ||
            downloadUri.scheme != 'https' ||
            downloadUri.host.isEmpty) {
          lastFailure = UpdateCheckResult.failed('invalid download URL');
          allNetworkFailures = false;
          continue;
        }
        final integrity = _extractAndroidAssetIntegrity(body, selected.version);
        return UpdateCheckResult.updateAvailable(
          version: selected.version,
          downloadUrl: downloadUrl,
          expectedSha256: integrity.sha256,
          expectedSize: integrity.size,
        );
      } on TimeoutException {
        lastFailure = UpdateCheckResult.networkFailed('release API timed out');
      } on IOException {
        // Socket/TLS/connection failures: reachable-network category.
        lastFailure = UpdateCheckResult.networkFailed(
          'release API unreachable',
        );
      } catch (error) {
        lastFailure = UpdateCheckResult.failed(error.toString());
        allNetworkFailures = false;
      } finally {
        client?.close(force: true);
      }
    }

    if (allNetworkFailures && lastFailure != null) {
      return lastFailure;
    }
    return lastFailure ?? UpdateCheckResult.failed('release API failed');
  }

  Future<List<int>> _readCapped(HttpClientResponse response) async {
    final builder = BytesBuilder(copy: false);
    await for (final chunk in response) {
      if (builder.length + chunk.length > maxResponseBytes) {
        throw const FormatException('release payload too large');
      }
      builder.add(chunk);
    }
    return builder.takeBytes();
  }

  Future<void> _notifyAvailableUpdate(
    UpdateCheckResult result,
    AppStrings strings,
    int epoch,
  ) async {
    if (_disposed ||
        _manualEpoch != epoch ||
        _postedVersion == result.version) {
      return;
    }
    final candidateUrls = _resolveDownloadUrls(result.downloadUrl.trim());
    var posted = false;
    if (candidateUrls != null) {
      try {
        posted = await _platform.showUpdateNotification(
          title: strings.updateNotificationTitle,
          text: strings.updateNotificationText(result.version),
          downloadUrl: result.downloadUrl,
          candidateUrls: candidateUrls,
          version: result.version,
          expectedSha256: result.expectedSha256,
          expectedSize: result.expectedSize,
          notificationTitle: strings.updateDownloading(result.version),
          verifyingText: strings.updateVerifying(result.version),
          readyTitle: strings.updateReadyTitle,
          readyText: strings.updateReadyText(result.version),
        );
      } catch (_) {
        posted = false;
      }
    }
    if (_disposed || _manualEpoch != epoch) {
      if (posted) await _clearUpdateNotification();
      return;
    }
    if (posted) {
      _postedVersion = result.version;
      _noticeVersion = null;
      _noticeDownloadUrl = null;
      _noticeResult = null;
    } else {
      // Notification permission/channel is unavailable (we must not request it
      // here); fall back to a clickable in-app notice.
      _noticeVersion = result.version;
      _noticeDownloadUrl = result.downloadUrl;
      _noticeResult = result;
    }
    _notify();
  }

  Future<void> _clearUpdateNotification() async {
    _postedVersion = null;
    _noticeVersion = null;
    _noticeDownloadUrl = null;
    _noticeResult = null;
    try {
      // Always ask the shell to cancel the update id: a notification left by a
      // previous process must not survive a later definitive "up to date".
      await _platform.clearUpdateNotification().timeout(connectTimeout);
    } catch (_) {
      // Clearing is best effort; a later successful check retries it.
    }
  }
}
