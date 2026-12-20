import 'dart:async';
import 'dart:io';

import 'package:dvda_maker/src/localization/app_strings.dart';
import 'package:dvda_maker/src/services/platform_service.dart';
import 'package:dvda_maker/src/services/update_service.dart';
import 'package:flutter_test/flutter_test.dart';

const _githubApiUrl =
    'https://api.github.com/repos/Yuzuriha03/DVD-Audio-Maker/releases/latest';
const _fallbackApiUrls = <String>[
  _githubApiUrl,
  'https://gh-proxy.com/https://api.github.com/repos/Yuzuriha03/DVD-Audio-Maker/releases/latest',
  'https://gh-proxy.org/https://api.github.com/repos/Yuzuriha03/DVD-Audio-Maker/releases/latest',
  'https://dvda.maphymistry.com/releases/latest',
];
const _fallbackDownloadUrls = <String>[
  _url,
  'https://gh-proxy.com/https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/'
      'v1.3/DVD-Audio-Maker-v1.3-android-arm64.apk',
  'https://gh-proxy.org/https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/'
      'v1.3/DVD-Audio-Maker-v1.3-android-arm64.apk',
  'https://dvda.maphymistry.com/releases/download/'
      'v1.3/DVD-Audio-Maker-v1.3-android-arm64.apk',
];
const _url =
    'https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/download/'
    'v1.3/DVD-Audio-Maker-v1.3-android-arm64.apk';
const _sha256 =
    '93d23f4621c73b4fbfe80bccbc26e13749637afc4fa6b3cb3ed59eee1f77012d';

class _Platform extends PlatformService {
  _Platform({this.allowNotifications = true});

  final bool allowNotifications;
  final posted = <String>[];
  final postedCandidates = <List<String>?>[];
  final startedDownloads = <String>[];
  final startedCandidates = <List<String>?>[];
  bool cancelled = false;
  bool installed = false;

  @override
  Future<AppVersion?> appVersion() async =>
      const AppVersion(version: '1.2.0', buildNumber: 2);

  @override
  Future<bool> showUpdateNotification({
    required String title,
    required String text,
    required String downloadUrl,
    List<String>? candidateUrls,
    String? version,
    String? expectedSha256,
    int? expectedSize,
    String? notificationTitle,
    String? verifyingText,
    String? readyTitle,
    String? readyText,
  }) async {
    posted.add(downloadUrl);
    postedCandidates.add(candidateUrls);
    return allowNotifications;
  }

  @override
  Future<void> clearUpdateNotification() async {}

  @override
  Future<bool> startUpdateDownload({
    required String url,
    required String version,
    List<String>? candidateUrls,
    String? expectedSha256,
    int? expectedSize,
    String? notificationTitle,
    String? verifyingText,
    String? readyTitle,
    String? readyText,
  }) async {
    startedDownloads.add(url);
    startedCandidates.add(candidateUrls);
    return true;
  }

  @override
  Future<bool> retryUpdateDownload() async {
    startedDownloads.add('native-retry');
    return true;
  }

  @override
  Future<UpdateDownloadEvent?> getUpdateDownloadState() async => null;

  @override
  Future<void> clearUpdateDownloadState() async {}

  @override
  Future<void> cancelUpdateDownload() async {
    cancelled = true;
  }

  @override
  Future<bool> installDownloadedUpdate() async {
    installed = true;
    return true;
  }
}

class _Headers implements HttpHeaders {
  @override
  void set(String name, Object value, {bool preserveHeaderCase = false}) {}

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Response extends Stream<List<int>> implements HttpClientResponse {
  _Response(this.statusCode, this.data);

  @override
  final int statusCode;
  final List<int> data;

  @override
  int get contentLength => -1;

  @override
  StreamSubscription<List<int>> listen(
    void Function(List<int>)? onData, {
    Function? onError,
    void Function()? onDone,
    bool? cancelOnError,
  }) => Stream.value(data).listen(
    onData,
    onError: onError,
    onDone: onDone,
    cancelOnError: cancelOnError,
  );

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Request implements HttpClientRequest {
  _Request(this.response);
  final Future<HttpClientResponse> Function() response;

  @override
  final headers = _Headers();

  @override
  bool followRedirects = true;

  @override
  Future<HttpClientResponse> close() => response();

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _Client implements HttpClient {
  _Client(this.request);
  final _Request request;
  bool closed = false;
  int calls = 0;

  @override
  Duration? connectionTimeout;

  @override
  Future<HttpClientRequest> getUrl(Uri url) async {
    expect(url.scheme, 'https');
    calls++;
    return request;
  }

  @override
  void close({bool force = false}) => closed = true;

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

class _RoutingClient implements HttpClient {
  _RoutingClient(this.handler, this.requestedUrls);
  final Future<HttpClientResponse> Function(Uri url) handler;
  final List<String> requestedUrls;
  final List<_Request> requests = [];
  int closedCount = 0;

  @override
  Duration? connectionTimeout;

  @override
  Future<HttpClientRequest> getUrl(Uri url) async {
    expect(url.scheme, 'https');
    requestedUrls.add(url.toString());
    final req = _Request(() => handler(url));
    requests.add(req);
    return req;
  }

  @override
  void close({bool force = false}) => closedCount++;

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

UpdateService _service(
  _Platform platform,
  _Client client, {
  bool newer = false,
  UpdateDownloadUrls? updateDownloadUrls,
}) {
  return UpdateService(
    platform: platform,
    updateApiUrls: () => const ['https://example.invalid/releases/latest'],
    updateDownloadUrls: updateDownloadUrls,
    selectUpdate: (version, body) {
      expect(version, '1.2.0');
      if (body != 'fixture') throw const FormatException('invalid fixture');
      return newer ? (version: 'v1.3', downloadUrl: _url) : null;
    },
    clientFactory: () => client,
    maxResponseBytes: 24,
  );
}

void main() {
  const strings = AppStrings.english;

  test('automatic checks stay silent for all non-update results', () async {
    final fixtures =
        <(Future<HttpClientResponse> Function(), UpdateCheckOutcome)>[
          (
            () async => _Response(200, 'fixture'.codeUnits),
            UpdateCheckOutcome.upToDate,
          ),
          (
            () async => throw const SocketException('offline'),
            UpdateCheckOutcome.networkFailed,
          ),
          (() async => _Response(302, []), UpdateCheckOutcome.failed),
          (
            () async => _Response(200, 'invalid'.codeUnits),
            UpdateCheckOutcome.failed,
          ),
          (
            () async => _Response(200, List.filled(25, 0)),
            UpdateCheckOutcome.failed,
          ),
        ];
    for (final (response, expected) in fixtures) {
      final platform = _Platform();
      final client = _Client(_Request(response));
      final service = _service(platform, client);
      await service.autoCheck(strings);
      expect(service.lastResult?.outcome, expected);
      expect(platform.posted, isEmpty);
      expect(service.inAppNotice, isFalse);
      expect(client.request.followRedirects, isFalse);
      expect(client.closed, isTrue);
      service.dispose();
    }
  });

  test(
    'automatic update uses the platform notification or an in-app fallback',
    () async {
      for (final allowed in [true, false]) {
        final platform = _Platform(allowNotifications: allowed);
        final client = _Client(
          _Request(() async => _Response(200, 'fixture'.codeUnits)),
        );
        final service = _service(platform, client, newer: true);
        await service.autoCheck(strings);
        expect(platform.posted, [_url]);
        expect(service.inAppNotice, !allowed);
        expect(service.noticeDownloadUrl, allowed ? null : _url);
        service.dispose();
      }
    },
  );

  test(
    'manual check joins an in-flight startup check without an automatic notice',
    () async {
      final platform = _Platform();
      final response = Completer<HttpClientResponse>();
      final client = _Client(_Request(() => response.future));
      final service = _service(platform, client, newer: true);
      final automatic = service.autoCheck(strings);
      final manual = service.check(manual: true);
      response.complete(_Response(200, 'fixture'.codeUnits));
      expect((await manual).downloadUrl, _url);
      await automatic;
      expect(client.calls, 1);
      expect(platform.posted, isEmpty);
      expect(service.inAppNotice, isFalse);
      service.dispose();
    },
  );

  test(
    'completion after dispose does not post a notice or notify listeners',
    () async {
      final platform = _Platform();
      final response = Completer<HttpClientResponse>();
      final client = _Client(_Request(() => response.future));
      final service = _service(platform, client, newer: true);
      var changes = 0;
      service.addListener(() => changes++);
      final automatic = service.autoCheck(strings);
      service.dispose();
      final before = changes;
      response.complete(_Response(200, 'fixture'.codeUnits));
      await automatic;
      expect(changes, before);
      expect(platform.posted, isEmpty);
    },
  );

  test(
    'startDownload requires SHA-256 and tracks progress, verification and install',
    () async {
      final platform = _Platform(allowNotifications: false);
      final client = _Client(
        _Request(() async => _Response(200, 'fixture'.codeUnits)),
      );
      final service = _service(platform, client, newer: true);

      // Missing SHA-256 is refused before invoking native download.
      final rejected = await service.startDownload(
        UpdateCheckResult.updateAvailable(version: 'v1.3', downloadUrl: _url),
        strings,
      );
      expect(rejected, isFalse);
      expect(platform.startedDownloads, isEmpty);
      expect(service.downloadPhase, UpdateDownloadPhase.failed);

      final started = await service.startDownload(
        UpdateCheckResult.updateAvailable(
          version: 'v1.3',
          downloadUrl: _url,
          expectedSha256: _sha256,
          expectedSize: 100,
        ),
        strings,
      );
      expect(started, isTrue);
      expect(platform.startedDownloads, [_url]);
      expect(service.downloadPhase, UpdateDownloadPhase.downloading);

      platform.onUpdateDownloadProgress?.call(
        const UpdateDownloadEvent(
          state: 'downloading',
          version: 'v1.3',
          downloaded: 50,
          total: 100,
        ),
      );
      expect(service.downloadProgress, closeTo(0.5, 0.001));

      platform.onUpdateDownloadProgress?.call(
        const UpdateDownloadEvent(
          state: 'verifying',
          version: 'v1.3',
          downloaded: 100,
          total: 100,
        ),
      );
      expect(service.downloadPhase, UpdateDownloadPhase.verifying);

      platform.onUpdateDownloadProgress?.call(
        const UpdateDownloadEvent(
          state: 'ready',
          version: 'v1.3',
          downloaded: 100,
          total: 100,
        ),
      );
      expect(service.downloadPhase, UpdateDownloadPhase.ready);
      expect(await service.installDownloadedUpdate(), isTrue);
      expect(platform.installed, isTrue);

      await service.cancelDownload();
      expect(platform.cancelled, isTrue);
      expect(service.downloadPhase, UpdateDownloadPhase.idle);
      service.dispose();
    },
  );

  test(
    'parseReleaseBodySha256 matches Rust SHA-256 section rules',
    () {
      const apk = 'DVD-Audio-Maker-v1.3-android-arm64.apk';
      const backtickBody =
          '## Notes\n\n### SHA-256\n| File | SHA-256 |\n| --- | --- |\n'
          '| `$apk` | `$_sha256` |\n';
      const plainBody =
          '### SHA-256\n| File | SHA-256 |\n| --- | --- |\n'
          '| $apk | $_sha256 |\n';
      const wrongHeadingBody =
          '### Other\n| `$apk` | `$_sha256` |\n### SHA-256\n| File | SHA-256 |\n';

      expect(parseReleaseBodySha256(backtickBody, apk), _sha256);
      expect(parseReleaseBodySha256(plainBody, apk), _sha256);
      expect(parseReleaseBodySha256(wrongHeadingBody, apk), isNull);
    },
  );

  test('fallback chain succeeds at Tier 1 without hitting mirrors', () async {
    final platform = _Platform();
    final visited = <String>[];
    final clients = <_RoutingClient>[];
    final service = UpdateService(
      platform: platform,
      updateApiUrls: () => _fallbackApiUrls,
      updateDownloadUrls: (_) => _fallbackDownloadUrls,
      selectUpdate: (version, body) =>
          body == 'fixture' ? (version: 'v1.3', downloadUrl: _url) : null,
      clientFactory: () {
        final client = _RoutingClient(
          (url) async => _Response(200, 'fixture'.codeUnits),
          visited,
        );
        clients.add(client);
        return client;
      },
    );
    final result = await service.check(manual: true);
    expect(result.outcome, UpdateCheckOutcome.updateAvailable);
    expect(result.downloadUrl, _url);
    expect(visited, [_githubApiUrl]);
    expect(clients.every((c) => c.closedCount == 1), isTrue);
    expect(clients.first.requests.first.followRedirects, isFalse);
    service.dispose();
  });

  test(
    'fallback chain tries gh-proxy.com, gh-proxy.org, then maphymistry',
    () async {
      for (final successIndex in [1, 2, 3]) {
        final platform = _Platform();
        final visited = <String>[];
        final clients = <_RoutingClient>[];
        final service = UpdateService(
          platform: platform,
          updateApiUrls: () => _fallbackApiUrls,
          updateDownloadUrls: (_) => _fallbackDownloadUrls,
          selectUpdate: (version, body) =>
              body == 'fixture' ? (version: 'v1.3', downloadUrl: _url) : null,
          clientFactory: () {
            final client = _RoutingClient((url) async {
              final idx = _fallbackApiUrls.indexOf(url.toString());
              if (idx == 0) {
                throw const SocketException('blocked');
              }
              if (idx == 1 && successIndex > 1) {
                return _Response(403, 'forbidden'.codeUnits);
              }
              if (idx == 2 && successIndex > 2) {
                throw TimeoutException('slow mirror');
              }
              return _Response(200, 'fixture'.codeUnits);
            }, visited);
            clients.add(client);
            return client;
          },
        );
        final result = await service.check(manual: true);
        expect(result.outcome, UpdateCheckOutcome.updateAvailable);
        expect(visited, _fallbackApiUrls.sublist(0, successIndex + 1));
        expect(clients.every((c) => c.closedCount == 1), isTrue);
        service.dispose();
      }
    },
  );

  test(
    'fallback chain returns networkFailed when all 4 tiers fail with network errors',
    () async {
      final platform = _Platform();
      final visited = <String>[];
      final clients = <_RoutingClient>[];
      final service = UpdateService(
        platform: platform,
        updateApiUrls: () => _fallbackApiUrls,
        selectUpdate: (_, _) => null,
        clientFactory: () {
          final client = _RoutingClient(
            (_) async => throw const SocketException('offline'),
            visited,
          );
          clients.add(client);
          return client;
        },
      );
      final result = await service.check(manual: true);
      expect(result.outcome, UpdateCheckOutcome.networkFailed);
      expect(visited, _fallbackApiUrls);
      expect(clients.every((c) => c.closedCount == 1), isTrue);
      service.dispose();
    },
  );

  test(
    'updateDownloadUrls forwards ordered candidateUrls and rejects invalid lists',
    () async {
      final platform = _Platform(allowNotifications: true);
      final client = _Client(
        _Request(() async => _Response(200, 'fixture'.codeUnits)),
      );
      final service = _service(
        platform,
        client,
        newer: true,
        updateDownloadUrls: (_) => _fallbackDownloadUrls,
      );
      await service.autoCheck(strings);
      expect(platform.postedCandidates, [_fallbackDownloadUrls]);

      final started = await service.startDownload(
        UpdateCheckResult.updateAvailable(
          version: 'v1.3',
          downloadUrl: _url,
          expectedSha256: _sha256,
        ),
        strings,
      );
      expect(started, isTrue);
      expect(platform.startedCandidates, [_fallbackDownloadUrls]);
      service.dispose();

      // Empty, throwing, or non-HTTPS candidate lists must be rejected.
      for (final resolver in <UpdateDownloadUrls>[
        (_) => const [],
        (_) => throw const FormatException('bad url'),
        (_) => const ['http://example.invalid/app.apk'],
      ]) {
        final badPlatform = _Platform(allowNotifications: true);
        final badClient = _Client(
          _Request(() async => _Response(200, 'fixture'.codeUnits)),
        );
        final badService = _service(
          badPlatform,
          badClient,
          newer: true,
          updateDownloadUrls: resolver,
        );
        await badService.autoCheck(strings);
        expect(badPlatform.posted, isEmpty);
        expect(badService.inAppNotice, isTrue);

        final ok = await badService.startDownload(
          UpdateCheckResult.updateAvailable(
            version: 'v1.3',
            downloadUrl: _url,
            expectedSha256: _sha256,
          ),
          strings,
        );
        expect(ok, isFalse);
        expect(badPlatform.startedDownloads, isEmpty);
        expect(badService.downloadPhase, UpdateDownloadPhase.failed);
        badService.dispose();
      }
    },
  );
}
