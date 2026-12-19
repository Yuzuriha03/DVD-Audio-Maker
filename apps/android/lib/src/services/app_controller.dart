import 'dart:async';
import 'dart:convert';
import 'dart:ui' show Color;

import 'package:flutter/foundation.dart';

import '../../bridge.dart';
import '../localization/app_strings.dart';
import '../models/app_settings.dart';
import 'platform_service.dart';
import 'saf_documents.dart';
import 'settings_store.dart';

/// Lifecycle of one `AppBridge.runProfile` invocation.
enum TaskPhase { idle, running, success, failure, cancelled }

/// One diagnostic row returned by the Rust application layer.
class AppDiagnostic {
  const AppDiagnostic({
    required this.code,
    required this.message,
    this.severity = 'error',
  });

  final String code;
  final String message;
  final String severity;

  // The Rust producer sends normalized levels. Older task responses used names.
  bool get isWarning =>
      const {'1', 'warning', 'warn'}.contains(severity.trim().toLowerCase());
  bool get isInfo =>
      const {'0', 'info'}.contains(severity.trim().toLowerCase());
}

/// Parsed outcome of a profile action.
class TaskOutcome {
  const TaskOutcome({
    required this.ok,
    this.cancelled = false,
    required this.message,
    required this.diagnostics,
    required this.log,
    required this.done,
    required this.total,
    required this.raw,
  });

  final bool ok;

  /// True only when the shared Rust sequence reported an authoritative user
  /// cancellation. Hosts must not infer this from an empty failure text.
  final bool cancelled;
  final String message;
  final List<AppDiagnostic> diagnostics;
  final String log;
  final int done;
  final int total;
  final Map<String, dynamic> raw;

  bool get unfinished => raw['Unfinished'] == true;

  /// Same outcome with the shared final progress (delivery/finish tail).
  TaskOutcome withProgress(int done, int total) {
    return TaskOutcome(
      ok: ok,
      cancelled: cancelled,
      message: message,
      diagnostics: diagnostics,
      log: log,
      done: done,
      total: total,
      raw: raw,
    );
  }

  /// Task-owned folder holding the product while Flutter exports it to SAF.
  ///
  /// The shared Rust sequence sets it only when verification succeeded and the
  /// platform still has to deliver the product.
  String? get deliveryDirectory {
    final value = raw['FinalDirectory'];
    if (value is String && value.trim().isNotEmpty) {
      return value;
    }
    return null;
  }

  factory TaskOutcome.fromJson(Map<String, dynamic> json) {
    return TaskOutcome(
      ok: json['Ok'] == true,
      cancelled: json['Cancelled'] == true,
      message: _stringValue(json['Message']),
      diagnostics: _parseDiagnostics(json['Diagnostics']),
      log: _stringValue(json['Log']),
      done: _intValue(json['ProgressDone']),
      total: _intValue(json['ProgressTotal']),
      raw: json,
    );
  }

  factory TaskOutcome.failure(String message) {
    return TaskOutcome(
      ok: false,
      message: message,
      diagnostics: const <AppDiagnostic>[],
      log: '',
      done: 0,
      total: 0,
      raw: const <String, dynamic>{},
    );
  }

  /// Successful outcome for an operation the shared Rust side already finished,
  /// such as retrying the delivery cleanup after a failed finish.
  factory TaskOutcome.success(
    String message, {
    int done = 0,
    int total = 0,
    String log = '',
  }) {
    return TaskOutcome(
      ok: true,
      message: message,
      diagnostics: const <AppDiagnostic>[],
      log: log,
      done: done,
      total: total,
      raw: const <String, dynamic>{'Ok': true},
    );
  }

  /// Tolerant parser: the native bridge always returns JSON, but an unexpected
  /// payload should surface as a readable failure instead of crashing.
  static TaskOutcome parse(String raw) {
    try {
      final dynamic decoded = jsonDecode(raw);
      if (decoded is Map) {
        return TaskOutcome.fromJson(Map<String, dynamic>.from(decoded));
      }
    } on FormatException {
      // Fall through to a raw failure message.
    }
    return TaskOutcome.failure(raw);
  }

  static String _stringValue(Object? value) {
    if (value is String) {
      return value;
    }
    if (value == null) {
      return '';
    }
    return value.toString();
  }

  static int _intValue(Object? value) {
    if (value is int) {
      return value;
    }
    if (value is num) {
      return value.toInt();
    }
    if (value is String) {
      return int.tryParse(value) ?? 0;
    }
    return 0;
  }

  static List<AppDiagnostic> _parseDiagnostics(Object? value) {
    if (value is! List) {
      return const <AppDiagnostic>[];
    }
    final result = <AppDiagnostic>[];
    for (final item in value) {
      if (item is Map) {
        final map = Map<String, dynamic>.from(item);
        result.add(
          AppDiagnostic(
            code: _stringValue(map['Code']),
            message: _stringValue(map['Message']),
            severity: _stringValue(map['Severity'] ?? map['severity']).isEmpty
                ? 'error'
                : _stringValue(map['Severity'] ?? map['severity']),
          ),
        );
      } else if (item != null) {
        result.add(AppDiagnostic(code: '', message: item.toString()));
      }
    }
    return result;
  }
}

/// Owns the editable profile, persisted settings, and the running task state.
///
/// `AppBridge.runProfile` runs the Rust work off the UI thread; this class
/// polls `AppBridge.progress()` on a timer so the interface never blocks.
/// A formatted log view produced by the shared Rust log formatter.
class FormattedLogView {
  const FormattedLogView({
    required this.text,
    required this.problemText,
    required this.problems,
  });

  final String text;
  final String problemText;
  final int problems;
}

typedef LogFormatter = FormattedLogView Function(String language, String log);
typedef LineFormatter = String Function(String language, String line);
typedef TaskProgressReader = BridgeProgress Function({
  required int lastRevision,
});

/// Injectable bridge entry points so widget/SAF tests never need a live Rust
/// library; production keeps the shared `AppBridge` implementations.
typedef TaskBridgeRunner = Future<String> Function(
  String profileJson,
  String action,
);
typedef ProfileIssueValidator = List<ProfileIssueView> Function(
  String valuesJson,
  bool forTask,
);
typedef ProfileIssueText = String Function(String language, String code);

// Explicit adapters: `AppBridge.profileValidate` takes named arguments, so its
// tear-off is not assignable to the positional typedef above.
List<ProfileIssueView> _defaultValidateProfile(
  String valuesJson,
  bool forTask,
) => AppBridge.profileValidate(valuesJson: valuesJson, forTask: forTask);

/// Default formatter: classification, hiding and localization are shared in
/// Rust, so the Flutter layer never owns log rules.
FormattedLogView defaultLogFormatter(String language, String log) {
  final formatted = AppBridge.formatLog(language, log);
  return FormattedLogView(
    text: formatted.text,
    problemText: formatted.problemText,
    problems: formatted.problems.toInt(),
  );
}

enum _DiscardOutcome { deleted, nothing, failed }

class _DiscardResult {
  const _DiscardResult(this.outcome, [this.error = '']);

  final _DiscardOutcome outcome;
  final String error;
}

class AppController extends ChangeNotifier {
  AppController({
    required this.settings,
    required this.store,
    required this.platform,
    this.logFormatter = defaultLogFormatter,
    LineFormatter? lineFormatter,
    this.bridgeInit,
    TaskBridgeRunner? bridgeRunProfile,
    ProfileIssueValidator? bridgeValidateProfile,
    ProfileIssueText? bridgeIssueMessage,
    TaskProgressReader? bridgeProgress,
    this.logFilter = AppBridge.filterLog,
    this.readExport = AppBridge.exportLog,
  }) : _lineFormatter =
           lineFormatter ??
           (identical(logFormatter, defaultLogFormatter)
               ? AppBridge.formatLine
               : (language, line) => logFormatter(language, line).text),
       _bridgeRunProfile = bridgeRunProfile ?? AppBridge.runProfile,
       _bridgeProgress = bridgeProgress ?? AppBridge.progress,
       _bridgeValidateProfile =
           bridgeValidateProfile ?? _defaultValidateProfile,
       _bridgeIssueMessage =
           bridgeIssueMessage ?? AppBridge.profileIssueMessage {
    platform.onProgress = _handleIoProgress;
    platform.onSystemPaletteChanged = _applySystemPalette;
  }

  static bool _bridgeInitialized = false;

  final AppSettings settings;
  final SettingsStore store;
  final PlatformService platform;
  final LogFormatter logFormatter;
  final String Function(String, String) logFilter;
  final Future<String> Function(int) readExport;
  final LineFormatter _lineFormatter;
  final Future<void> Function()? bridgeInit;
  final TaskBridgeRunner _bridgeRunProfile;
  final ProfileIssueValidator _bridgeValidateProfile;
  final ProfileIssueText _bridgeIssueMessage;
  final TaskProgressReader _bridgeProgress;

  static const String _safDescriptorPath = 'saf-descriptors';
  static const int _progressTotal = 1000;
  static const int _exportStart = 920;
  static const int _exportEnd = 990;
  final List<SafDocumentCollection> _documentCollections = [];

  TaskPhase _phase = TaskPhase.idle;
  String _activeAction = '';
  int _done = 0;
  int _total = 0;
  String _progressText = '';
  final List<String> _logChunks = [];
  final List<String> _deliveryLog = [];
  String get _logText => _logChunks.join('\n');
  int _logSession = 0;
  int _lastNativeSession = 0;
  int _formattedChunks = 0;
  int _problemEvents = 0;
  List<String> _lines = [];
  List<String> _issues = [];
  List<String> _matches = [];
  String _query = '';
  bool _searchIssues = false;
  int _searchedLines = 0;
  String _message = '';
  String _failureAction = '';
  List<AppDiagnostic> _diagnostics = const <AppDiagnostic>[];
  bool _cancelRequested = false;
  bool _rustBuildInFlight = false;
  bool _cleanupRunning = false;
  String? _initError;
  String? _initErrorCode;
  String _initErrorDetail = '';
  Timer? _pollTimer;
  Timer? _saveTimer;
  Timer? _elapsedTimer;
  bool _exporting = false;
  int _elapsedSeconds = 0;
  bool _disposed = false;
  bool _runtimePathsReady = true;
  bool _runtimeFontsVerified = false;
  Future<void>? _runtimeFontsFuture;
  bool _deliveryCleanupPending = false;
  String _cleanupDetail = '';
  String _lastNotificationSignature = '';
  String _formattedLogLanguage = '';
  String _rawProgressLanguage = '';
  String _rawProgressSource = '';
  int _logRevision = 0;

  TaskPhase get phase => _phase;
  String get activeAction => _activeAction;
  int get done => _done;
  int get total => _total;
  String get progressText => _progressText;

  String get logText => logRows(issuesOnly: false).join('\n');
  String get problemLogText => logRows(issuesOnly: true).join('\n');

  bool get hasLog => _logChunks.isNotEmpty || _logSession != 0;

  String filteredLog({required bool issuesOnly, required String query}) =>
      logRows(issuesOnly: issuesOnly, query: query).join('\n');

  // The list only grows within a view. A reset creates a fresh list so an
  // outgoing animation can safely keep rendering its old rows.
  List<String> logRows({required bool issuesOnly, String query = ''}) {
    _ensureLogFormatted();
    final source = issuesOnly ? _issues : _lines;
    if (query.trim().isEmpty) return source;
    if (_query != query || _searchIssues != issuesOnly) {
      _query = query;
      _searchIssues = issuesOnly;
      _matches = [];
      _searchedLines = 0;
    }
    if (_searchedLines < source.length) {
      final text = source.skip(_searchedLines).join('\n');
      final matched = logFilter(text, query);
      if (matched.isNotEmpty) _matches.addAll(matched.split('\n'));
      _searchedLines = source.length;
    }
    return _matches;
  }

  void _resetView() {
    _formattedChunks = 0;
    _problemEvents = 0;
    _lines = [];
    _issues = [];
    _matches = [];
    _searchedLines = 0;
  }

  void _resetLog([String text = '']) {
    _logSession = 0;
    _logRevision = 0;
    _logChunks.clear();
    _deliveryLog.clear();
    if (text.isNotEmpty) _logChunks.add(text);
    _resetView();
  }

  void _ensureLogFormatted() {
    final language = settings.language;
    if (_formattedLogLanguage != language) {
      _resetView();
      _formattedLogLanguage = language;
    }
    if (_formattedChunks == _logChunks.length) return;
    final pending = _logChunks.skip(_formattedChunks).join('\n');
    final formatted = logFormatter(language, pending);
    if (formatted.text.isNotEmpty) _lines.addAll(formatted.text.split('\n'));
    if (formatted.problemText.isNotEmpty) {
      _issues.addAll(formatted.problemText.split('\n'));
    }
    _problemEvents += formatted.problems;
    _formattedChunks = _logChunks.length;
  }

  // Full snapshots occur at a task boundary or as a terminal response.
  void _acceptSnapshot(String text, int session) {
    if (session == _logSession && _logChunks.isNotEmpty) {
      var offset = 0;
      for (final chunk in _logChunks) {
        if (offset > 0 && !text.startsWith('\n', offset)) {
          offset = -1;
          break;
        }
        if (offset > 0) offset++;
        if (!text.startsWith(chunk, offset)) {
          offset = -1;
          break;
        }
        offset += chunk.length;
      }
      if (offset == text.length) return;
      if (offset >= 0 && text.startsWith('\n', offset)) {
        _logChunks.add(text.substring(offset + 1));
        return;
      }
    }
    _resetLog(text);
    _logSession = session;
  }

  void _rememberSession(Object? session) {
    if (session is int && session > _lastNativeSession) {
      _lastNativeSession = session;
    }
  }

  void _acceptOutcomeLog(TaskOutcome outcome) {
    if (outcome.log.isEmpty) return;
    final session = outcome.raw['LogSession'];
    _rememberSession(session);
    _acceptSnapshot(outcome.log, session is int ? session : _logSession);
  }

  String get message => _message;
  List<AppDiagnostic> get diagnostics => _diagnostics;
  bool get cancelRequested => _cancelRequested;
  String? get initError {
    if (_initError != null) {
      return _initError;
    }
    return switch (_initErrorCode) {
      'font' => strings.initFontError(_initErrorDetail),
      'paths' => strings.initPathsError,
      _ => null,
    };
  }

  bool get hasValidSampleRate =>
      settings.audioMode == 'external' ||
      settings.sampleRates.contains(settings.sampleRate);

  bool get hasValidBits {
    if (settings.audioMode == 'external') {
      return true;
    }
    final allowed = settings.audioMode == 'lpcm'
        ? settings.lpcmBits
        : settings.mlpBits;
    return allowed.contains(settings.bits);
  }

  String? get sampleRateIssue =>
      hasValidSampleRate ? null : profileIssueMessage('invalid_sample_rate');

  String? get bitsIssue =>
      hasValidBits ? null : profileIssueMessage('invalid_bits');

  String profileIssueMessage(String code) {
    try {
      final text = _bridgeIssueMessage(settings.language, code).trim();
      if (text.isNotEmpty && text != code) {
        return text;
      }
    } catch (_) {
      // Fall back to localized Flutter copy when the native bridge is
      // unavailable (for example in host widget tests).
    }
    return switch (code) {
      'invalid_bits' => strings.invalidBits,
      'invalid_sample_rate' => strings.invalidSampleRate,
      _ => code,
    };
  }

  bool get isRunning => _phase == TaskPhase.running;
  bool get isCancelled => _phase == TaskPhase.cancelled;

  /// True when the SAF export succeeded but the shared finish (cleanup) failed.
  ///
  /// The exported product exists and the task workspace is retained, so the
  /// user can retry the cleanup without rebuilding or re-exporting.
  bool get deliveryCleanupPending => _deliveryCleanupPending;

  /// Native detail of the failed finish, kept for diagnostics.
  String get cleanupDetail => _cleanupDetail;
  int get elapsedSeconds => _elapsedSeconds;
  int get problemCount {
    _ensureLogFormatted();
    return _problemEvents > 0
        ? _problemEvents
        : _diagnostics.where((item) => !item.isInfo).length;
  }

  AppStrings get strings => AppStrings.forCode(settings.language);

  double? get progressFraction {
    if (_total <= 1) {
      return null;
    }
    final value = _done / _total;
    if (value < 0) {
      return 0;
    }
    if (value > 1) {
      return 1;
    }
    return value;
  }

  /// Progress on the shared 0-100 scale, rendered as a percentage only.
  int? get progressPercent {
    if (_total <= 1) {
      return null;
    }
    final clamped = _done.clamp(0, _total);
    return (clamped * 100 / _total).round().clamp(0, 100);
  }

  String get statusText {
    if (_phase == TaskPhase.running) {
      return _cancelRequested ? strings.statusStopping : strings.statusRunning;
    }
    if (_phase == TaskPhase.success) {
      return strings.statusDone;
    }
    if (_phase == TaskPhase.failure) {
      if (_failureAction.startsWith('build')) {
        return strings.statusBuildFailed;
      }
      return strings.statusFailed;
    }
    if (_phase == TaskPhase.cancelled) {
      return strings.statusCancelled;
    }
    return strings.statusReady;
  }

  Future<void> initialize({bool deferRuntimeFonts = false}) async {
    String? bridgeError;
    String? pathsError;
    Map<String, String>? paths;
    final customBridgeInit = bridgeInit;
    await Future.wait<void>(<Future<void>>[
      if (customBridgeInit != null || !_bridgeInitialized)
        () async {
          try {
            if (customBridgeInit != null) {
              await customBridgeInit();
            } else {
              await AppBridge.init();
              _bridgeInitialized = true;
            }
          } catch (error) {
            bridgeError = error.toString();
          }
        }(),
      () async {
        try {
          paths = await platform.appPaths();
        } catch (error) {
          paths = null;
          pathsError = error.toString();
        }
      }(),
    ]);
    if (bridgeError != null) {
      _initError = bridgeError;
    }
    if (pathsError != null) {
      _initError = pathsError;
    }
    if (!deferRuntimeFonts) {
      await ensureRuntimeFontsReady(reportWarning: true);
    }
    final files = paths?['filesDir'];
    final build = paths?['buildDir'];
    if (files != null &&
        files.isNotEmpty &&
        build != null &&
        build.isNotEmpty) {
      _runtimePathsReady = true;
      settings.appFilesDir = files;
      settings.appWorkDir = build;
    } else {
      _runtimePathsReady = false;
      if (_initError == null && _initErrorCode == null) {
        _initErrorCode = 'paths';
      }
    }
    _normalizeFontPaths();
    // Appearance only: never let the wallpaper color delay or block startup.
    unawaited(refreshSystemPalette());
    // A failed delivery cleanup survives a process restart so the user can
    // retry the shared finish without rebuilding/exporting again.
    _deliveryCleanupPending = store.loadDeliveryCleanupPending();
    _cleanupDetail = _deliveryCleanupPending
        ? store.loadDeliveryCleanupDetail()
        : '';
    if (!_isCurrentPrivatePath(settings.sourceStagingPath)) {
      settings.sourceStagingPath = '';
    }
    if (!_isCurrentPrivatePath(settings.externalStagingPath)) {
      settings.externalStagingPath = '';
    }
    await persistNow();
    _notify();
  }

  /// Ensures the bundled menu font collection is installed into app-private
  /// storage before any Rust task starts. Concurrent callers share one
  /// in-flight installation future; a failed attempt clears the future so a
  /// subsequent build can retry.
  Future<void> ensureRuntimeFontsReady({bool reportWarning = false}) async {
    if (_runtimeFontsVerified) {
      return;
    }
    final existing = _runtimeFontsFuture;
    if (existing != null) {
      await existing;
      return;
    }
    final future = _installRuntimeFonts(reportWarning: reportWarning);
    _runtimeFontsFuture = future;
    try {
      await future;
    } finally {
      if (identical(_runtimeFontsFuture, future) && !_runtimeFontsVerified) {
        _runtimeFontsFuture = null;
      }
    }
  }

  Future<void> _installRuntimeFonts({required bool reportWarning}) async {
    try {
      final fonts = await platform.ensureRuntimeFonts();
      if (fonts != null && fonts['path'] is String) {
        _runtimeFontsVerified = true;
        if (_initErrorCode == 'font') {
          _initErrorCode = null;
          _initErrorDetail = '';
          _notify();
        }
      } else if (reportWarning && fonts != null && fonts['path'] is! String) {
        final reason = (fonts['error'] ?? 'unknown error').toString();
        if (_initError == null && _initErrorCode == null) {
          _initErrorCode = 'font';
          _initErrorDetail = reason;
          _notify();
        }
      }
    } catch (error) {
      if (reportWarning && _initError == null) {
        _initError = error.toString();
        _notify();
      }
    }
  }

  void update(void Function() mutate) {
    if (isRunning) {
      return;
    }
    mutate();
    _schedulePersist();
    _notify();
  }

  /// Updates the selected source folder and clears stale task UI state from
  /// the earlier folder so switching away from a cancelled/failed build does
  /// not keep showing the previous folder's status or "Resume" shortcut.
  void selectSourceDirectory(DirectorySelection selection) {
    if (isRunning) {
      return;
    }
    final changed =
        settings.source != selection.displayPath ||
        settings.sourceTreeUri != selection.treeUri;
    settings.source = selection.displayPath;
    settings.sourceTreeUri = selection.treeUri;
    // The mirror is built when a task starts, so the picker never blocks
    // on copying a large folder.
    settings.sourceStagingPath = '';
    settings.sourceMirrorDirty = true;
    if (changed) {
      _hasUnfinishedProgress = false;
      if (!_deliveryCleanupPending) {
        _phase = TaskPhase.idle;
        _activeAction = '';
        _failureAction = '';
        _elapsedSeconds = 0;
        _message = '';
        _resetLog();
        _rawProgressLanguage = '';
        _rawProgressSource = '';
        _progressText = '';
        _done = 0;
        _total = 0;
        _diagnostics = const <AppDiagnostic>[];
      }
    }
    _schedulePersist();
    _notify();
    if (changed) {
      unawaited(refreshUnfinishedProgress());
    }
  }

  void setLanguage(String code) {
    if (isRunning ||
        !settings.languages.contains(code) ||
        settings.language == code) {
      return;
    }
    settings.language = code;
    _schedulePersist();
    _notify();
  }

  void setTheme(String theme) {
    if (!const <String>{'system', 'light', 'dark'}.contains(theme)) {
      return;
    }
    settings.theme = theme;
    _schedulePersist();
    _notify();
  }

  /// Five-seed Android 12+ Material You palette, or null when dynamic color
  /// is unavailable. Appearance-only, so it may update mid-task.
  SystemDynamicPalette? get systemPalette => _systemPalette;
  SystemDynamicPalette? _systemPalette;

  /// Primary wallpaper accent color reported by Android 12+, or null when the
  /// device has no dynamic palette. Appearance-only, so it may change mid-task.
  Color? get systemAccent => _systemPalette?.primary;

  bool _hasUnfinishedProgress = false;

  /// Whether a resumable unfinished build is currently known to exist on disk.
  bool get hasUnfinishedProgress => _hasUnfinishedProgress;

  void setUnfinishedProgress(bool value) {
    if (_hasUnfinishedProgress == value) {
      return;
    }
    _hasUnfinishedProgress = value;
    _notify();
  }

  void _applySystemPalette(SystemDynamicPalette? palette) {
    if (_disposed || palette == _systemPalette) {
      return;
    }
    _systemPalette = palette;
    _notify();
  }

  /// Reloads the Material You wallpaper palette from the Android shell.
  Future<void> refreshSystemPalette() async {
    try {
      final palette = await platform.systemDynamicPalette();
      _applySystemPalette(palette);
    } catch (_) {
      // Keep the brand colors.
    }
  }

  void setDynamicColor(bool enabled) {
    if (settings.dynamicColor == enabled) {
      return;
    }
    settings.dynamicColor = enabled;
    _schedulePersist();
    _notify();
  }

  Future<void> persistNow() async {
    _saveTimer?.cancel();
    _saveTimer = null;
    try {
      await store.save(settings);
    } catch (_) {
      // Persistence is best effort; the in-memory form stays authoritative.
    }
  }

  String buildProfileJson() => jsonEncode(settings.toProfileJson());

  String buildTaskProfileJson() {
    final profile = settings.toProfileJson();
    final values = Map<String, Object>.from(profile['Values']! as Map);
    values['DVDA_SRC'] = settings.sourceStagingPath == _safDescriptorPath
        ? settings.source
        : settings.sourceStagingPath;
    final documentMap = <String, String>{};
    for (final collection in _documentCollections) {
      documentMap.addAll(collection.toProfileMap());
    }
    if (documentMap.isNotEmpty) {
      values['DVDA_SOURCE_DOCUMENTS'] = jsonEncode(documentMap);
    }
    // The shared sequence publishes into a task-owned transport folder and the
    // SAF adapter exports it; the profile only carries the user-visible folder
    // so every shared log/diagnostic names the real destination.
    values['DVDA_FINAL_DIR'] = '';
    values['DVDA_FINAL_DISPLAY_DIR'] = settings.finalDir;
    // Session-only SAF display path: the Android bridge maps source mirror
    // paths in logs/diagnostics back to the user-visible folder. Windows has no
    // such key and its output is unchanged.
    values['DVDA_SRC_DISPLAY_DIR'] = settings.source;
    values['DVDA_BUILD_DIR'] = settings.effectiveWorkDir;
    values['DVDA_MLP_EXTERNAL_DIR'] =
        settings.externalStagingPath == _safDescriptorPath
        ? settings.externalDir
        : settings.externalStagingPath;
    profile['Values'] = values;
    return jsonEncode(profile);
  }

  /// Probes whether an unfinished task directory exists when runtime paths are
  /// configured; skips uninitialized test environments without [appWorkDir].
  Future<void> refreshUnfinishedProgress() async {
    if (isRunning || !_runtimePathsReady || settings.appWorkDir.isEmpty) {
      return;
    }
    await checkUnfinished();
  }

  /// Whether a previous task left resumable progress behind.
  ///
  /// The bridge reports the status payload inside the outcome message, so both
  /// the nested and the flat layout are accepted here.
  Future<bool> checkUnfinished() async {
    if (isRunning || !_runtimePathsReady) {
      return false;
    }
    final requestedSource = settings.source;
    await persistNow();
    try {
      final raw = await _bridgeRunProfile(buildTaskProfileJson(), 'status');
      final result = unfinishedFromStatus(raw);
      if (_disposed || isRunning || settings.source != requestedSource) {
        return false;
      }
      if (result != _hasUnfinishedProgress) {
        _hasUnfinishedProgress = result;
        _notify();
      }
      return result;
    } catch (_) {
      return false;
    }
  }

  /// Public for tests; the UI only consumes [checkUnfinished].
  static bool unfinishedFromStatus(String raw) {
    Object? decoded;
    try {
      decoded = jsonDecode(raw);
    } catch (_) {
      return false;
    }
    if (decoded is! Map) {
      return false;
    }
    final message = decoded['Message'];
    if (message is String && message.trim().startsWith('{')) {
      try {
        final payload = jsonDecode(message);
        if (payload is Map && payload['Unfinished'] is bool) {
          return payload['Unfinished'] == true;
        }
      } catch (_) {
        // Fall through to the flat layout below.
      }
    }
    return decoded['Unfinished'] == true;
  }

  /// Deletes the unfinished task through the shared discard contract.
  ///
  /// Reads the shared discard result.
  ///
  /// The Windows/Android bridge wraps the action payload in the outer
  /// `{Ok, Message, ...}` envelope: the real `Discarded` flag lives inside the
  /// JSON `Message` string. `Discarded:false` is a valid "no progress to delete"
  /// result, not an error; only a failed bridge/discard keeps the pending retry
  /// state and aborts the merged cleanup.
  Future<_DiscardResult> _discardProgressResult() async {
    if (isRunning || !_runtimePathsReady) {
      return const _DiscardResult(
        _DiscardOutcome.failed,
        'A task is running or the app directories are unavailable',
      );
    }
    await persistNow();
    try {
      final raw = await _bridgeRunProfile(buildTaskProfileJson(), 'discard');
      final dynamic decoded = jsonDecode(raw);
      if (decoded is! Map || decoded['Ok'] != true) {
        return _DiscardResult(
          _DiscardOutcome.failed,
          _discardErrorMessage(decoded),
        );
      }
      _rememberSession(decoded['LogSession']);
      bool? discarded;
      final topLevel = decoded['Discarded'];
      if (topLevel is bool) {
        discarded = topLevel;
      } else {
        final message = decoded['Message'];
        if (message is Map && message['Discarded'] is bool) {
          discarded = message['Discarded'] as bool;
        } else if (message is String) {
          try {
            final inner = jsonDecode(message);
            if (inner is Map && inner['Discarded'] is bool) {
              discarded = inner['Discarded'] as bool;
            }
          } on FormatException {
            // A malformed inner payload is a real failure below.
          }
        }
      }
      if (discarded == null) {
        return const _DiscardResult(
          _DiscardOutcome.failed,
          'Cannot read the shared discard result',
        );
      }
      if (!discarded) {
        if (_hasUnfinishedProgress) {
          _hasUnfinishedProgress = false;
          _notify();
        }
        return const _DiscardResult(_DiscardOutcome.nothing);
      }
      _phase = TaskPhase.idle;
      _activeAction = '';
      _failureAction = '';
      _deliveryCleanupPending = false;
      _cleanupDetail = '';
      _hasUnfinishedProgress = false;
      await _saveDeliveryCleanup();
      _message = '';
      _resetLog();
      _rawProgressLanguage = '';
      _rawProgressSource = '';
      _progressText = '';
      _done = 0;
      _total = 0;
      _diagnostics = const <AppDiagnostic>[];
      _notify();
      return const _DiscardResult(_DiscardOutcome.deleted);
    } catch (error) {
      return _DiscardResult(_DiscardOutcome.failed, error.toString());
    }
  }

  String _discardErrorMessage(Object? decoded) {
    if (decoded is Map) {
      final message = decoded['Message'];
      if (message is String && message.trim().isNotEmpty) {
        return message;
      }
    }
    return 'Cannot delete the unfinished task';
  }

  /// True only when the shared action really removed a task directory.
  Future<bool> discardProgress() async {
    if (isRunning || _cleanupRunning || !_runtimePathsReady) {
      return false;
    }
    _cleanupRunning = true;
    try {
      return (await _discardProgressResult()).outcome ==
          _DiscardOutcome.deleted;
    } finally {
      _cleanupRunning = false;
    }
  }

  Future<TaskOutcome?> runAction(String action) async {
    if (!action.startsWith('build') || isRunning || _cleanupRunning) {
      return null;
    }
    _normalizeFontPaths();
    final validationError = _validateTask();
    if (validationError != null) {
      return _failBeforeTask(validationError, action: action);
    }
    if (!_runtimePathsReady) {
      return _failBeforeTask(
        initError ?? strings.initPathsError,
        action: action,
      );
    }
    // Claim the running state before the first await so a double tap cannot
    // start two concurrent native tasks. The SAF mirror for a newly picked
    // folder is built here, which can take a while for a large folder.
    _beginAction(action);
    // The shared menu renderer reads the bundled font from app-private storage;
    // await the shared post-frame installation (or start it if not yet queued).
    await ensureRuntimeFontsReady();
    await persistNow();
    if (_disposed) {
      return null;
    }
    try {
      String? inputError;
      if (!_cancelRequested) {
        inputError = await _ensureSourceReady();
      }
      if (!_stopPreparing &&
          inputError == null &&
          settings.audioMode == 'external') {
        inputError = await _ensureExternalReady();
      }
      if (_disposed) {
        return null;
      }
      if (_cancelRequested) {
        _applyOutcome(action, TaskOutcome.failure(''), cancelled: true);
        return null;
      }
      if (inputError != null) {
        return _failBeforeTask(inputError);
      }
      _startPolling();

      TaskOutcome outcome;
      _rustBuildInFlight = true;
      try {
        final raw = await _bridgeRunProfile(buildTaskProfileJson(), action);
        outcome = TaskOutcome.parse(raw);
      } catch (error) {
        outcome = TaskOutcome.failure(error.toString());
      } finally {
        _rustBuildInFlight = false;
      }

      // Keep the final native log even when SAF export or cleanup later fails.
      _acceptOutcomeLog(outcome);
      _diagnostics = outcome.diagnostics;
      var cancelled = false;
      if (outcome.ok && action.startsWith('build')) {
        final delivery = outcome.deliveryDirectory;
        if (delivery != null) {
          // The shared sequence owns the final 100%; while the SAF adapter
          // exports, progress moves across 92% -> 99% and never reaches 100%.
          _stopPolling();
          _done = _exportStart;
          _total = _progressTotal;
          _progressText = strings.exportingOutput;
          _notify();
          if (_cancelRequested) {
            cancelled = true;
            outcome = TaskOutcome.failure('');
          } else {
            final exported = await exportOutput(delivery);
            if (exported.cancelled) {
              cancelled = true;
              outcome = TaskOutcome.failure('');
            } else if (!exported.ok) {
              outcome = TaskOutcome.failure(strings.exportFailed);
            } else {
              // The export adapter released this task's SAF source mirrors; drop
              // their stale paths so the next task rebuilds them from the grant.
              settings.sourceStagingPath = '';
              settings.externalStagingPath = '';
              _done = _exportEnd;
              _total = _progressTotal;
              _progressText = strings.cleaningWorkspace;
              _notify();
              // Only a verified export may finish the shared task. A null, failed
              // or throwing finish is a cleanup failure: never success, keep the
              // resumable workspace and allow a retry.
              _deliveryCleanupPending = true;
              await _saveDeliveryCleanup();
              final finished = await finishDeliveredTask();
              if (finished == null || !finished.ok) {
                _cleanupDetail = finished?.message ?? '';
                await _saveDeliveryCleanup();
                outcome = TaskOutcome.failure(strings.cleanupFailedRetained);
              } else {
                _deliveryCleanupPending = false;
                _cleanupDetail = '';
                await _saveDeliveryCleanup();
                outcome = outcome.withProgress(finished.done, finished.total);
              }
            }
          }
        }
      }
      _stopPolling();
      // Only the shared authoritative cancellation flag (or an adapter-level
      // cancel that already aborted the platform I/O) may paint the outcome as
      // a user stop. A real failure that happened after a stop request stays a
      // failure and keeps its diagnostics.
      if (cancelled || outcome.cancelled) {
        _applyOutcome(action, outcome, cancelled: true);
      } else {
        if (outcome.ok && !_deliveryCleanupPending) {
          _hasUnfinishedProgress = false;
        }
        _applyOutcome(action, outcome);
      }
      return outcome;
    } finally {
      _rustBuildInFlight = false;
      await _closeDocumentCollections();
    }
  }

  Future<void> _closeDocumentCollections() async {
    final collections = List<SafDocumentCollection>.from(_documentCollections);
    _documentCollections.clear();
    for (final collection in collections) {
      await collection.close();
    }
  }

  void cancel() {
    if (!isRunning || _cancelRequested) {
      return;
    }
    _cancelRequested = true;
    if (_rustBuildInFlight) {
      try {
        AppBridge.cancel();
      } catch (_) {
        // The task will fail on its own if the bridge is unavailable.
      }
    }
    // Also abort the SAF I/O adapters: they run before/around the Rust task and
    // otherwise keep copying a large ISO after the user pressed cancel.
    unawaited(_cancelPlatformIo());
    _notify();
  }

  Future<void> _cancelPlatformIo() async {
    try {
      await platform.cancelTaskIo();
    } catch (_) {
      // The next adapter call reports a real failure.
    }
  }

  Future<void> cancelAndWait() async {
    cancel();
    while (isRunning && !_disposed) {
      await Future<void>.delayed(const Duration(milliseconds: 100));
    }
  }

  Future<DirectorySelection?> pickDirectory(
    String current, {
    bool linkForNative = true,
  }) => platform.pickDirectory(initial: current, linkForNative: linkForNative);

  Future<String?> pickFont() => platform.pickFont();

  Future<bool> openProfileFromDevice() async {
    final text = await platform.openProfile();
    if (text == null) {
      return false;
    }
    settings.applyProfileJson(text);
    await persistNow();
    _notify();
    if (settings.appWorkDir.isNotEmpty) {
      unawaited(refreshUnfinishedProgress());
    }
    return true;
  }

  Future<bool> saveProfileToDevice() async {
    final issue = _validateProfile(forTask: false);
    if (issue != null) throw FormatException(issue);
    await persistNow();
    return platform.saveProfile(
      buildProfileJson(),
      suggestedName: 'dvda-profile.json',
    );
  }

  /// Runs the transactional SAF export of the task-local product.
  ///
  /// The adapter writes and verifies temporary SAF documents and only then
  /// replaces the visible ISO; the app-private SAF mirrors consumed by this task
  /// are released by the adapter itself on success.
  Future<ExportResult> exportOutput(String sourcePath) async {
    if (settings.finalTreeUri.isEmpty || sourcePath.isEmpty) {
      return ExportResult.failure('NO_TARGET');
    }
    final cachePaths = <String>[
      if (settings.sourceStagingPath.isNotEmpty) settings.sourceStagingPath,
      if (settings.externalStagingPath.isNotEmpty) settings.externalStagingPath,
    ];
    _exporting = true;
    try {
      return await platform.exportDirectory(
        sourcePath,
        settings.finalTreeUri,
        cachePaths: cachePaths,
      );
    } catch (error) {
      return ExportResult.failure('EXPORT_EXCEPTION: $error');
    } finally {
      _exporting = false;
    }
  }

  void _normalizeFontPaths() {
    String normalize(String value, String fallback) {
      final font = AppSettings.migrateLegacyFont(value);
      if (font.startsWith('${settings.appFilesDir}/fonts/')) {
        return font;
      }
      return AppSettings.portableFont(font, fallback);
    }

    // Empty means "use the shared language default"; the desktop profile
    // keeps the same empty value, so profiles stay portable across platforms.
    settings.fontSc = normalize(settings.fontSc, '');
    settings.fontJp = normalize(settings.fontJp, '');
    settings.fontKr = normalize(settings.fontKr, '');
  }

  void _beginAction(String action) {
    _phase = TaskPhase.running;
    _activeAction = action;
    _cancelRequested = false;
    _rustBuildInFlight = false;
    _failureAction = '';
    if (action.startsWith('build')) {
      // A new build owns a fresh workspace; an earlier cleanup failure must not
      // keep offering a retry for a workspace the shared sequence replaced.
      _deliveryCleanupPending = false;
      _cleanupDetail = '';
      unawaited(_saveDeliveryCleanup());
    }
    _done = 0;
    _total = 0;
    _rawProgressLanguage = '';
    _rawProgressSource = '';
    _progressText = '';
    _resetLog();
    _message = '';
    _diagnostics = const <AppDiagnostic>[];
    _startElapsedTimer();
    _notify();
  }

  // The Rust poller only runs between input preparation and SAF delivery.
  // Timer.tick includes missed ticks when Android resumes a suspended app.
  void _startElapsedTimer() {
    _elapsedTimer?.cancel();
    _elapsedSeconds = 0;
    _elapsedTimer = Timer.periodic(const Duration(seconds: 1), (timer) {
      _elapsedSeconds = timer.tick;
      _notify();
    });
  }

  TaskOutcome _failBeforeTask(String message, {String? action}) {
    _stopPolling();
    _elapsedTimer?.cancel();
    _done = 0;
    _total = 0;
    _elapsedSeconds = 0;
    _diagnostics = const <AppDiagnostic>[];
    if (action != null) {
      _failureAction = action;
    } else if (_activeAction.isNotEmpty) {
      _failureAction = _activeAction;
    }
    _progressText = '';
    _cancelRequested = false;
    _phase = TaskPhase.failure;
    _message = message;
    _resetLog(message);
    _notify();
    return TaskOutcome.failure(message);
  }

  bool _isCurrentPrivatePath(String path) {
    if (path.isEmpty || path == _safDescriptorPath) {
      return true;
    }
    final root = settings.appFilesDir;
    return root.isNotEmpty &&
        path.startsWith('$root/saf-mirror/') &&
        !path.contains('/saf-links/');
  }

  bool get _stopPreparing => _cancelRequested || _disposed;

  Future<String?> _ensureSourceReady() => _ensureNativeInput(
    treeUri: settings.sourceTreeUri,
    nativePath: settings.sourceStagingPath,
    displayRoot: settings.source,
    mirrorRole: 'source',
    missingMessage: strings.selectSourceRequired,
    force: settings.sourceMirrorDirty,
    apply: (path) => settings.sourceStagingPath = path,
    markClean: () => settings.sourceMirrorDirty = false,
  );

  Future<String?> _ensureExternalReady() => _ensureNativeInput(
    treeUri: settings.externalTreeUri,
    nativePath: settings.externalStagingPath,
    displayRoot: settings.externalDir,
    mirrorRole: 'external',
    allowDescriptors: false,
    missingMessage: strings.selectExternalRequired,
    force: settings.externalMirrorDirty,
    apply: (path) => settings.externalStagingPath = path,
    markClean: () => settings.externalMirrorDirty = false,
  );

  /// Returns null when the app-private input for a SAF tree is ready, or the
  /// message that must be shown when it cannot be prepared.
  Future<String?> _ensureNativeInput({
    required String treeUri,
    required String nativePath,
    required String displayRoot,
    required String mirrorRole,
    bool allowDescriptors = true,
    required String missingMessage,
    required bool force,
    required ValueChanged<String> apply,
    required VoidCallback markClean,
  }) async {
    if (treeUri.isEmpty) {
      if (nativePath.isEmpty) {
        return missingMessage;
      }
      if (!_isCurrentPrivatePath(nativePath)) {
        apply('');
        return missingMessage;
      }
      try {
        if (await platform.validatePrivateDirectory(nativePath)) {
          return null;
        }
      } catch (error) {
        apply('');
        return error.toString();
      }
      apply('');
      return missingMessage;
    }
    if (allowDescriptors && platform.supportsSafDescriptors) {
      try {
        final collection = await platform.openSourceDocuments(
          displayRoot,
          treeUri,
        );
        if (!_stopPreparing && collection.documents.isNotEmpty) {
          _documentCollections.add(collection);
          apply(_safDescriptorPath);
          markClean();
          return null;
        }
        await collection.close();
      } catch (_) {
        // Descriptor-less providers use the bounded mirror fallback below.
      }
    }
    if (_stopPreparing) {
      return null;
    }
    DirectorySelection? linked;
    try {
      linked = force
          ? await platform.linkDirectory(treeUri, role: mirrorRole)
          : await platform.ensureSourceLink(treeUri, role: mirrorRole);
    } catch (error) {
      if (_stopPreparing) {
        return null;
      }
      apply('');
      markClean();
      if (error is PlatformBridgeException && error.code == 'SAF_NO_SPACE') {
        return strings.sourceSpaceInsufficient;
      }
      return error.toString();
    }
    if (_stopPreparing) {
      return null;
    }
    final path = linked?.nativePath ?? '';
    markClean();
    if (path.isEmpty || !_isCurrentPrivatePath(path)) {
      apply('');
      return linked == null
          ? missingMessage
          : 'Cannot read the selected folder: ${linked.displayPath}';
    }
    if (nativePath != path) {
      apply(path);
      await persistNow();
    }
    return null;
  }

  /// Runs the shared finish tail after a verified SAF export.
  ///
  /// The shared sequence decides and performs the cleanup; this adapter only
  /// tells it that the user-visible delivery completed. Failure is reported, not
  /// swallowed: the caller shows a localized cleanup failure and keeps the
  /// resumable workspace so the finish can be retried.
  @protected
  Future<TaskOutcome?> finishDeliveredTask() async {
    if (!_runtimePathsReady) {
      return TaskOutcome.failure(
        'The app-private working directories are unavailable',
      );
    }
    try {
      final finished = TaskOutcome.parse(
        await _bridgeRunProfile(buildTaskProfileJson(), 'finish_delivery'),
      );
      _rememberSession(finished.raw['LogSession']);
      if (finished.log.isNotEmpty) {
        _logChunks.add(finished.log);
        _deliveryLog.add(finished.log);
      }
      return finished;
    } catch (error) {
      return TaskOutcome.failure(error.toString());
    }
  }

  /// Retries the shared finish tail after a failed delivery cleanup.
  ///
  /// The exported product is already in the user folder, so only the workspace
  /// cleanup is repeated; success is only reported when the shared finish
  /// reports it.
  Future<TaskOutcome?> retryDeliveryCleanup() async {
    if (isRunning ||
        _cleanupRunning ||
        !_deliveryCleanupPending ||
        !_runtimePathsReady) {
      return null;
    }
    _cleanupRunning = true;
    _phase = TaskPhase.running;
    _activeAction = 'finish_delivery';
    _cancelRequested = false;
    _done = _exportEnd;
    _total = _progressTotal;
    _progressText = strings.cleanupRetrying;
    _message = '';
    _startElapsedTimer();
    _notify();
    try {
      final finished = await finishDeliveredTask();
      _stopPolling();
      if (finished != null && finished.ok) {
        _deliveryCleanupPending = false;
        _cleanupDetail = '';
        await _saveDeliveryCleanup();
        final total = finished.total > 1 ? finished.total : 100;
        final done = finished.done > 0 ? finished.done : total;
        final outcome = TaskOutcome.success(
          strings.statusDone,
          done: done,
          total: total,
          log: _logText,
        );
        _applyOutcome('finish_delivery', outcome);
        _notify();
        return outcome;
      }
      _deliveryCleanupPending = true;
      _cleanupDetail = finished?.message ?? '';
      await _saveDeliveryCleanup();
      final failure = TaskOutcome.failure(strings.cleanupFailedRetained);
      _applyOutcome('finish_delivery', failure);
      _notify();
      return failure;
    } finally {
      _cleanupRunning = false;
    }
  }

  Future<CleanupResult> _runInternalCacheCleanup() async {
    try {
      return await platform.cleanupInternalCaches();
    } catch (error) {
      return CleanupResult(ok: false, error: error.toString());
    }
  }

  /// Removes known rebuildable app-private caches left by older versions.
  ///
  /// Explicit user-confirmed recovery only; the current task still uses the
  /// shared finish, and user-granted SAF folders, the unfinished workspace and
  /// exported ISOs are never deleted.
  Future<CleanupResult> cleanupInternalCaches() async {
    if (isRunning || _cleanupRunning) {
      return const CleanupResult(ok: false, error: 'A task is running');
    }
    _cleanupRunning = true;
    try {
      return await _runInternalCacheCleanup();
    } finally {
      _cleanupRunning = false;
    }
  }

  /// Deletes the unfinished task through the shared discard contract and then
  /// releases the rebuildable app-private I/O caches through the existing
  /// Kotlin cache adapter.
  ///
  /// This does not introduce a second cleanup policy: the workspace is removed
  /// by the shared discard action and the adapters own the app-private mirrors.
  /// A running task or an unreachable app directory fails the whole operation.
  Future<CleanupResult> discardProgressAndCleanup() async {
    if (isRunning || _cleanupRunning || !_runtimePathsReady) {
      return const CleanupResult(
        ok: false,
        error: 'A task is running or the app directories are unavailable',
      );
    }
    _cleanupRunning = true;
    try {
      final discard = await _discardProgressResult();
      if (discard.outcome == _DiscardOutcome.failed) {
        // A real discard failure keeps the pending retry state and aborts the
        // merged cleanup; it must never look like a successful cleanup.
        return CleanupResult(ok: false, error: discard.error);
      }
      final cleanup = await _runInternalCacheCleanup();
      if (!cleanup.ok) {
        return CleanupResult(
          ok: false,
          freedBytes: cleanup.freedBytes,
          deleted: cleanup.deleted,
          error: cleanup.error,
        );
      }
      // No progress to delete is a valid outcome: the cache cleanup still runs.
      final progressDiscarded = discard.outcome == _DiscardOutcome.deleted;
      if (!progressDiscarded) {
        // No workspace exists, so an earlier finish-cleanup retry flag is stale.
        _deliveryCleanupPending = false;
        _cleanupDetail = '';
        await _saveDeliveryCleanup();
        _notify();
      }
      return CleanupResult(
        ok: true,
        freedBytes: cleanup.freedBytes,
        deleted: cleanup.deleted,
        progressDiscarded: progressDiscarded,
      );
    } finally {
      _cleanupRunning = false;
    }
  }

  Future<bool> openOutputFolder() {
    if (settings.finalTreeUri.isEmpty) {
      return Future<bool>.value(false);
    }
    return platform.openOutput(settings.finalTreeUri);
  }

  Future<bool> exportLog() async {
    final stamp = DateTime.now().toIso8601String().replaceAll(':', '-');
    final session = _logSession;
    // A cleanup attempt has its own native session. Attach its messages to
    // the build being exported, including any retry and retained directory.
    final suffix = _deliveryLog.join('\n');
    var text = session == 0 ? _logText : await readExport(session);
    if (session != 0 && suffix.isNotEmpty) text = '$text\n$suffix';
    return platform.saveTextFile(
      text,
      suggestedName: 'dvda-log-$stamp.txt',
      mimeType: 'text/plain',
    );
  }

  String? _validateProfile({required bool forTask}) {
    final issues = _bridgeValidateProfile(
      jsonEncode(settings.validationValues()),
      forTask,
    );
    return issues.isEmpty ? null : profileIssueMessage(issues.first.code);
  }

  String? _validateTask() {
    try {
      final issue = _validateProfile(forTask: true);
      if (issue != null) return issue;
    } catch (_) {
      // A native startup failure is reported by the task itself.
    }
    if (settings.sourceStagingPath.isEmpty && settings.sourceTreeUri.isEmpty) {
      return strings.selectSourceRequired;
    }
    if (settings.finalTreeUri.isEmpty) {
      return strings.selectFinalRequired;
    }
    if (settings.audioMode == 'external' &&
        settings.externalStagingPath.isEmpty &&
        settings.externalTreeUri.isEmpty) {
      return strings.selectExternalRequired;
    }
    return null;
  }

  /// Returns the real problem text for a failed action, rather than the generic
  /// shared "failed" status. The shared Rust log formatter owns problem
  /// classification, so the dialog and task page use identical wording.
  String failureDetail(TaskOutcome outcome) {
    final problems = outcome.log == _logText
        ? problemLogText.trim()
        : outcome.log.trim().isEmpty
        ? ''
        : logFormatter(settings.language, outcome.log).problemText.trim();
    if (problems.isNotEmpty) {
      return problems;
    }
    final diagnostics = outcome.diagnostics
        .where((issue) => issue.message.trim().isNotEmpty)
        .map((issue) => issue.message.trim())
        .join('\n');
    if (diagnostics.isNotEmpty) {
      return diagnostics;
    }
    return outcome.message.trim().isNotEmpty
        ? outcome.message.trim()
        : statusText;
  }

  void _applyOutcome(
    String action,
    TaskOutcome outcome, {
    bool cancelled = false,
  }) {
    final userCancelled = cancelled || outcome.cancelled;
    _phase = userCancelled
        ? TaskPhase.cancelled
        : outcome.ok
        ? TaskPhase.success
        : TaskPhase.failure;
    if (_phase == TaskPhase.failure) {
      _failureAction = action;
    } else {
      _failureAction = '';
    }
    _activeAction = action;
    _elapsedTimer?.cancel();
    _cancelRequested = false;
    _message = outcome.message;
    _progressText = '';
    if (outcome.done > 0) {
      _done = outcome.done;
    }
    if (outcome.total > 1) {
      _total = outcome.total;
    }
    _notify();
  }

  void _startPolling() {
    _pollTimer?.cancel();
    final previousSession = _lastNativeSession;
    _pollTimer = Timer.periodic(const Duration(milliseconds: 250), (_) {
      if (_disposed || _phase != TaskPhase.running) {
        return;
      }
      try {
        final progress = _bridgeProgress(lastRevision: _logRevision);
        // The asynchronous Rust worker can start after the first timer tick.
        // Ignore the last task's counters as well as its log in that window.
        if (progress.logSession != 0 &&
            progress.logSession <= previousSession) {
          return;
        }
        _rememberSession(progress.logSession);
        final String progressText;
        if (_rawProgressLanguage == settings.language &&
            _rawProgressSource == progress.text) {
          progressText = _progressText;
        } else {
          _rawProgressLanguage = settings.language;
          _rawProgressSource = progress.text;
          progressText = _formatSingleLine(progress.text);
        }
        final logChanged =
            progress.logRevision != _logRevision ||
            progress.logSession != _logSession;
        if (logChanged) {
          if (progress.logReset || progress.logSession != _logSession) {
            _acceptSnapshot(progress.log, progress.logSession);
          } else if (progress.log.isNotEmpty) {
            _logChunks.add(progress.log);
          }
          _logRevision = progress.logRevision;
        }
        final changed =
            progress.done != _done ||
            progress.total != _total ||
            progressText != _progressText ||
            logChanged;
        final monotonic = _total <= 0
            ? progress.done >= _done
            : progress.done * _total >= _done * progress.total;
        if (monotonic) {
          _done = progress.done;
          _total = progress.total;
        }
        _progressText = progressText;
        if (changed) {
          _notify();
        }
      } catch (_) {
        // Keep polling; the bridge may still be initializing.
      }
    });
  }

  void _stopPolling() {
    _pollTimer?.cancel();
    _pollTimer = null;
  }

  void _schedulePersist() {
    _saveTimer?.cancel();
    _saveTimer = Timer(const Duration(milliseconds: 450), () {
      persistNow();
    });
  }

  Future<void> _saveDeliveryCleanup() async {
    try {
      await store.saveDeliveryCleanupPending(
        _deliveryCleanupPending,
        detail: _cleanupDetail,
      );
    } catch (_) {
      // Persistence is best effort; the in-memory state still drives the UI.
    }
  }

  void _notify() {
    if (!_disposed) {
      _syncStatusNotification();
      notifyListeners();
    }
  }

  /// Short human-readable status for the notification and Live Update.
  ///
  /// The bridge progress text is a JSON event line, which must never leak into
  /// the system UI.
  String _notificationProgressText() {
    final label = switch (_activeAction) {
      _ => strings.actionBuild,
    };
    final percent = progressPercent;
    if (percent != null) {
      return '$label $percent%';
    }
    return label;
  }

  /// Drops raw wire payloads; only readable text may reach the progress label.
  @visibleForTesting
  static String sanitizeProgressText(String text) {
    final trimmed = text.trim();
    if (trimmed.isEmpty) {
      return '';
    }
    if (trimmed.startsWith('{') || trimmed.startsWith('[TASK]')) {
      return '';
    }
    return trimmed;
  }

  /// Progress event from the transactional SAF export adapter.
  ///
  /// The shared Rust progress still owns the final 100 after finish reports it.
  void _handleIoProgress(TaskIoProgress progress) {
    if (!isRunning || !_exporting || _cancelRequested) {
      return;
    }
    // Each ISO is written and checked separately, even in a multi-disc set.
    final text = switch (progress.kind) {
      'export' => strings.exportProgress(progress.done, progress.total),
      'verify' => strings.verifyIsoProgress(progress.done, progress.total),
      'finalize' => strings.finalizingOutput,
      _ => null,
    };
    if (text == null) return;
    var nextDone = _done;
    var nextTotal = _total;
    final total = progress.totalBytes ?? progress.total;
    final done = progress.bytesDone ?? progress.done;
    if (total > 0) {
      final span = _exportEnd - _exportStart;
      final clamped = done.clamp(0, total);
      final mapped = _exportStart + (clamped * span) ~/ total;
      nextTotal = _progressTotal;
      if (mapped > nextDone) {
        nextDone = mapped;
      }
    }
    if (text == _progressText && nextDone == _done && nextTotal == _total) {
      return;
    }
    _progressText = text;
    _done = nextDone;
    _total = nextTotal;
    _notify();
  }

  /// Formats one bridge progress line with the same shared formatter.
  String _formatSingleLine(String raw) {
    if (raw.trim().isEmpty) {
      return '';
    }
    return sanitizeProgressText(_lineFormatter(settings.language, raw));
  }

  /// Test hook: seeds progress counters without a running Rust task.
  @visibleForTesting
  void applyProgressForTest({
    required int done,
    required int total,
    String text = '',
  }) {
    _done = done;
    _total = total;
    _progressText = text;
  }

  void _syncStatusNotification() {
    if (_phase == TaskPhase.idle) {
      if (_lastNotificationSignature == 'idle') {
        return;
      }
      _lastNotificationSignature = 'idle';
      unawaited(platform.clearStatusNotification().onError((_, _) {}));
      return;
    }
    final running = _phase == TaskPhase.running;
    final text = running
        ? _notificationProgressText()
        : (_message.isNotEmpty ? _message : statusText);
    final progress = running
        ? progressFraction
        : (_phase == TaskPhase.success ? 1.0 : null);
    final percentBucket = running ? (progressPercent ?? -1) : -2;
    final signature = '${_phase.name}|$running|$percentBucket|$text';
    if (signature == _lastNotificationSignature) {
      return;
    }
    _lastNotificationSignature = signature;
    unawaited(
      platform
          .updateStatusNotification(
            title: 'DVD-Audio Maker',
            text: text,
            progress: progress,
            ongoing: running,
          )
          .onError((_, _) {}),
    );
  }

  @override
  void dispose() {
    _disposed = true;
    platform.onProgress = null;
    platform.onSystemPaletteChanged = null;
    _stopPolling();
    _elapsedTimer?.cancel();
    _saveTimer?.cancel();
    _saveTimer = null;
    super.dispose();
  }
}
