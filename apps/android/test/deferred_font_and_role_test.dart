import 'dart:async';

import 'package:dvda_maker/bridge.dart';
import 'package:dvda_maker/src/models/app_settings.dart';
import 'package:dvda_maker/src/models/profile_catalog.dart';
import 'package:dvda_maker/src/services/app_controller.dart';
import 'package:dvda_maker/src/services/platform_service.dart';
import 'package:dvda_maker/src/services/settings_store.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'profile_catalog_fixture.dart';

const String _filesRoot = '/data/user/0/com.dvda.maker/files';
const String _buildRoot = '/data/user/0/com.dvda.maker/files/build';
const String _sourceMirror =
    '/data/user/0/com.dvda.maker/files/saf-mirror/source';
const String _externalMirror =
    '/data/user/0/com.dvda.maker/files/saf-mirror/external';

class _RecordingPlatform extends PlatformService {
  @override
  bool get supportsSafDescriptors => false;

  int fontCalls = 0;
  Completer<Map<String, Object?>?>? fontCompleter;
  final List<(String method, String treeUri, String? role)> mirrorCalls =
      <(String, String, String?)>[];

  @override
  Future<Map<String, String>?> appPaths() async => <String, String>{
    'filesDir': _filesRoot,
    'buildDir': _buildRoot,
  };

  @override
  Future<Map<String, Object?>?> ensureRuntimeFonts() {
    fontCalls++;
    final gate = fontCompleter;
    if (gate != null) {
      return gate.future;
    }
    return Future<Map<String, Object?>?>.value(<String, Object?>{
      'path': '$_filesRoot/runtime/fonts/DvdaNotoCJK-Regular.ttc',
      'installed': false,
    });
  }

  @override
  Future<bool> validatePrivateDirectory(String path) async => true;

  @override
  Future<DirectorySelection?> ensureSourceLink(
    String treeUri, {
    String? role,
  }) async {
    mirrorCalls.add(('ensureSourceLink', treeUri, role));
    final external = role == 'external';
    return DirectorySelection(
      displayPath: external ? '/sdcard/External' : '/sdcard/Music',
      nativePath: external ? _externalMirror : _sourceMirror,
      treeUri: treeUri,
    );
  }

  @override
  Future<DirectorySelection?> linkDirectory(
    String treeUri, {
    String? role,
  }) async {
    mirrorCalls.add(('linkDirectory', treeUri, role));
    final external = role == 'external';
    return DirectorySelection(
      displayPath: external ? '/sdcard/External' : '/sdcard/Music',
      nativePath: external ? _externalMirror : _sourceMirror,
      treeUri: treeUri,
    );
  }

  @override
  Future<ExportResult> exportDirectory(
    String sourcePath,
    String treeUri, {
    List<String> cachePaths = const <String>[],
  }) async => const ExportResult(ok: true, cancelled: false);
}

AppController _buildController(
  _RecordingPlatform platform,
  SettingsStore store,
  AppSettings settings,
) {
  return AppController(
    settings: settings,
    store: store,
    platform: platform,
    bridgeInit: () async {},
    bridgeRunProfile: (profileJson, action) async =>
        '{"Ok":true,"Summary":"done","Log":"done"}',
    bridgeValidateProfile: (valuesJson, forTask) => const <ProfileIssueView>[],
    bridgeIssueMessage: (language, code) => code,
    logFormatter: (language, log) =>
        FormattedLogView(text: log, problemText: '', problems: 0),
    lineFormatter: (language, line) => line,
  );
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  setUp(() {
    SharedPreferences.setMockInitialValues(<String, Object>{});
    ProfileCatalog.install(testCatalog());
  });

  test(
    'deferred font install skips startup await and deduplicates concurrent callers',
    () async {
      final store = await SettingsStore.open();
      final platform = _RecordingPlatform()
        ..fontCompleter = Completer<Map<String, Object?>?>();
      final settings = AppSettings()
        ..language = 'en'
        ..source = '/sdcard/Music'
        ..sourceTreeUri = 'content://tree/music'
        ..finalDir = '/sdcard/Out'
        ..finalTreeUri = 'content://tree/out'
        ..audioMode = 'lpcm';
      final controller = _buildController(platform, store, settings);

      await controller.initialize(deferRuntimeFonts: true);
      expect(platform.fontCalls, 0);

      final first = controller.ensureRuntimeFontsReady(reportWarning: true);
      final second = controller.ensureRuntimeFontsReady();
      expect(platform.fontCalls, 1);

      platform.fontCompleter!.complete(<String, Object?>{
        'path': '$_filesRoot/runtime/fonts/DvdaNotoCJK-Regular.ttc',
        'installed': true,
      });
      await Future.wait<void>(<Future<void>>[first, second]);

      // Subsequent calls reuse the verified result without re-invoking platform.
      await controller.ensureRuntimeFontsReady();
      expect(platform.fontCalls, 1);
      controller.dispose();
    },
  );

  test(
    'source and external SAF mirror requests pass distinct mirror roles',
    () async {
      final store = await SettingsStore.open();
      final platform = _RecordingPlatform();
      final settings = AppSettings()
        ..language = 'en'
        ..source = '/sdcard/Music'
        ..sourceTreeUri = 'content://tree/music'
        ..sourceMirrorDirty = false
        ..finalDir = '/sdcard/Out'
        ..finalTreeUri = 'content://tree/out'
        ..audioMode = 'external'
        ..externalDir = '/sdcard/External'
        ..externalTreeUri = 'content://tree/external'
        ..externalMirrorDirty = true;
      final controller = _buildController(platform, store, settings);

      await controller.initialize(deferRuntimeFonts: true);
      final outcome = await controller.runAction('build');
      expect(outcome?.ok, isTrue);
      expect(platform.fontCalls, 1);
      expect(platform.mirrorCalls, <(String, String, String?)>[
        ('ensureSourceLink', 'content://tree/music', 'source'),
        ('linkDirectory', 'content://tree/external', 'external'),
      ]);
      controller.dispose();
    },
  );
}
