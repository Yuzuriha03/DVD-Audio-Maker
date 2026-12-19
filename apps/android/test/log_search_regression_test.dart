import 'dart:convert';

import 'package:dvda_maker/src/models/app_settings.dart';
import 'package:dvda_maker/src/models/profile_catalog.dart';
import 'package:dvda_maker/src/services/app_controller.dart';
import 'package:dvda_maker/src/services/platform_service.dart';
import 'package:dvda_maker/src/services/settings_store.dart';
import 'package:dvda_maker/src/theme/app_theme.dart';
import 'package:dvda_maker/src/ui/sections/task_section.dart';
import 'package:dvda_maker/src/ui/widgets/expressive.dart';
import 'package:dvda_maker/src/ui/widgets/log_panel.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'profile_catalog_fixture.dart';

const _filesDir = '/data/user/0/com.dvda.maker/files';
const _buildDir = '$_filesDir/build';
const _sourceMirror = '$_filesDir/saf-mirror/source';

class _RecordingPlatform extends PlatformService {
  final List<String> exports = <String>[];

  @override
  bool get supportsSafDescriptors => false;

  @override
  Future<Map<String, String>?> appPaths() async => <String, String>{
    'filesDir': _filesDir,
    'buildDir': _buildDir,
  };

  @override
  Future<Map<String, Object?>?> ensureRuntimeFonts() async => <String, Object?>{
    'path': '$_filesDir/runtime/fonts/DvdaNotoCJK-Regular.ttc',
    'installed': false,
  };

  @override
  Future<bool> validatePrivateDirectory(String path) async => true;

  @override
  Future<DirectorySelection?> ensureSourceLink(
    String treeUri, {
    String? role,
  }) async =>
      DirectorySelection(
        displayPath: '/sdcard/Music',
        nativePath: _sourceMirror,
        treeUri: treeUri,
      );

  @override
  Future<ExportResult> exportDirectory(
    String sourcePath,
    String treeUri, {
    List<String> cachePaths = const <String>[],
  }) async => const ExportResult(ok: true, cancelled: false);

  @override
  Future<bool> saveTextFile(
    String content, {
    String suggestedName = 'dvda-log.txt',
    String mimeType = 'text/plain',
  }) async {
    exports.add(content);
    return true;
  }

  @override
  Future<void> updateStatusNotification({
    required String title,
    required String text,
    double? progress,
    required bool ongoing,
  }) async {}

  @override
  Future<void> clearStatusNotification() async {}
}

FormattedLogView _formatLog(String _, String raw) {
  final lines = raw.split('\n');
  final problems = lines
      .where((line) => line.startsWith('ERROR:') || line.startsWith('WARNING:'))
      .toList();
  return FormattedLogView(
    text: raw,
    problemText: problems.join('\n'),
    problems: problems.length,
  );
}

String _filterLog(String text, String query) {
  final needle = query.trim().toLowerCase();
  if (needle.isEmpty) {
    return text;
  }
  return text
      .split('\n')
      .where((line) => line.toLowerCase().contains(needle))
      .join('\n');
}

Future<({AppController controller, _RecordingPlatform platform})>
_createController({
  required String log,
  List<Map<String, Object>> diagnostics = const <Map<String, Object>>[],
}) async {
  SharedPreferences.setMockInitialValues(<String, Object>{});
  final platform = _RecordingPlatform();
  final settings = AppSettings()
    ..language = 'en'
    ..source = '/sdcard/Music'
    ..sourceStagingPath = _sourceMirror
    ..sourceTreeUri = 'content://tree/source'
    ..sourceMirrorDirty = false
    ..finalDir = '/sdcard/Out'
    ..finalTreeUri = 'content://tree/output'
    ..appFilesDir = _filesDir
    ..appWorkDir = _buildDir;
  final controller = AppController(
    settings: settings,
    store: await SettingsStore.open(),
    platform: platform,
    bridgeRunProfile: (_, _) async => jsonEncode(<String, Object>{
      'Ok': false,
      'Message': 'encode failed',
      'Log': log,
      'Diagnostics': diagnostics,
      'ProgressDone': 50,
      'ProgressTotal': 100,
    }),
    bridgeValidateProfile: (_, _) => const [],
    bridgeIssueMessage: (_, code) => code,
    logFormatter: _formatLog,
    logFilter: _filterLog,
  );
  addTearDown(controller.dispose);
  await controller.runAction('build');
  return (controller: controller, platform: platform);
}

Widget _section(AppController controller) => MaterialApp(
  theme: AppTheme.light(),
  home: Scaffold(
    body: SingleChildScrollView(child: TaskSection(controller: controller)),
  ),
);

Finder _logField(String fieldKey) => find.descendant(
  of: find.byKey(ValueKey<String>(fieldKey)),
  matching: find.byType(TextField),
);

Future<void> _enterLogQuery(
  WidgetTester tester,
  String fieldKey,
  String query,
) async {
  final field = _logField(fieldKey);
  await tester.ensureVisible(field);
  await tester.enterText(field, query);
  await tester.pumpAndSettle();
}

void main() {
  setUpAll(() => ProfileCatalog.install(testCatalog()));

  testWidgets(
    'long logs stay virtualized, filter across all history, copy the view, and export the full log',
    (tester) async {
      String? clipboardText;
      final messenger =
          TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
      messenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
        if (call.method == 'Clipboard.setData') {
          clipboardText =
              (call.arguments as Map<Object?, Object?>)['text'] as String?;
        }
        return null;
      });
      addTearDown(
        () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
      );

      final rawLog = List<String>.generate(5000, (index) {
        if (index == 0) return 'ERROR: first failure';
        if (index == 4999) return 'WARNING: final warning';
        return 'INFO: track $index';
      }).join('\n');
      final built = await _createController(log: rawLog);
      final controller = built.controller;

      await tester.pumpWidget(_section(controller));
      await tester.pumpAndSettle();

      final list = find.descendant(
        of: find.byType(LogPanel),
        matching: find.byType(ListView),
      );
      expect(list, findsOneWidget);
      final builtRows = find.descendant(of: list, matching: find.byType(Text));
      expect(tester.widgetList(builtRows).length, lessThan(80));
      final scroll = tester.widget<ListView>(list).controller!;
      expect(scroll.position.pixels, greaterThan(0));
      scroll.jumpTo(0);
      await tester.pump();
      expect(find.text('ERROR: first failure'), findsOneWidget);

      await _enterLogQuery(tester, 'inline-log-search', 'first failure');
      expect(find.text('ERROR: first failure'), findsOneWidget);
      expect(find.textContaining('INFO: track'), findsNothing);

      final copy = find.byTooltip(controller.strings.copyLog);
      await tester.ensureVisible(copy);
      await tester.tap(copy);
      await tester.pump(const Duration(milliseconds: 100));
      expect(clipboardText, 'ERROR: first failure');

      final export = find.byTooltip(controller.strings.exportLog);
      await tester.ensureVisible(export);
      await tester.tap(export);
      await tester.pumpAndSettle();
      expect(built.platform.exports, <String>[rawLog]);

      await tester.tap(find.byTooltip(controller.strings.clearSearch));
      await tester.pumpAndSettle();
      await tester.ensureVisible(copy);
      await tester.tap(copy);
      await tester.pump(const Duration(milliseconds: 100));
      expect(clipboardText, rawLog);
    },
  );

  testWidgets(
    'search, issue filtering, clearing, and full screen stay synchronized',
    (tester) async {
      final built = await _createController(
        log: 'INFO: scan\nWARNING: slow seek\nERROR: corrupt frame\nINFO: done',
      );
      final controller = built.controller;
      await tester.pumpWidget(_section(controller));
      await tester.pumpAndSettle();

      await _enterLogQuery(tester, 'inline-log-search', 'seek');
      expect(find.text('WARNING: slow seek'), findsOneWidget);
      expect(find.text('ERROR: corrupt frame'), findsNothing);

      final filterGroup = find.byKey(const ValueKey('log-filter-group'));
      await tester.ensureVisible(filterGroup);
      await tester.tap(
        find.descendant(
          of: filterGroup,
          matching: find.text(controller.strings.onlyIssues),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.text('WARNING: slow seek'), findsOneWidget);

      final open = find.byTooltip(controller.strings.logFullscreen);
      await tester.ensureVisible(open);
      await tester.tap(open);
      await tester.pumpAndSettle();
      expect(
        tester
            .widget<TextField>(_logField('fullscreen-log-search'))
            .controller!
            .text,
        'seek',
      );
      expect(find.text('WARNING: slow seek'), findsOneWidget);

      await _enterLogQuery(tester, 'fullscreen-log-search', 'corrupt');
      expect(find.text('ERROR: corrupt frame'), findsOneWidget);
      expect(find.text('WARNING: slow seek'), findsNothing);

      Navigator.of(tester.element(find.byType(LogViewerPage))).pop();
      await tester.pumpAndSettle();
      expect(
        tester
            .widget<TextField>(_logField('inline-log-search'))
            .controller!
            .text,
        'corrupt',
      );
      expect(find.text('ERROR: corrupt frame'), findsOneWidget);
      expect(find.text('WARNING: slow seek'), findsNothing);
      expect(
        tester.widget<ConnectedButtonGroup<bool>>(filterGroup).selected,
        isTrue,
      );

      await tester.tap(find.byTooltip(controller.strings.clearSearch));
      await tester.pumpAndSettle();
      expect(find.text('WARNING: slow seek'), findsOneWidget);
      expect(find.text('ERROR: corrupt frame'), findsOneWidget);

      await _enterLogQuery(tester, 'inline-log-search', 'absent');
      expect(find.text(controller.strings.logEmptySearch), findsOneWidget);

      await tester.tap(find.byTooltip(controller.strings.clearSearch));
      await tester.pumpAndSettle();
      await tester.tap(
        find.descendant(
          of: filterGroup,
          matching: find.text(controller.strings.logAll),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.text('INFO: scan'), findsOneWidget);
      expect(find.text('INFO: done'), findsOneWidget);
    },
  );

  testWidgets(
    'diagnostic tiles distinguish severity and an empty issue view has its own label',
    (tester) async {
      final built = await _createController(
        log: '[INFO] scanning\n[INFO] done',
        diagnostics: const <Map<String, Object>>[
          <String, Object>{
            'Code': 'I',
            'Message': 'Info note',
            'Severity': '0',
          },
          <String, Object>{
            'Code': 'W',
            'Message': 'Warning note',
            'Severity': '1',
          },
          <String, Object>{
            'Code': 'E',
            'Message': 'Error note',
            'Severity': '2',
          },
        ],
      );
      final controller = built.controller;
      await tester.pumpWidget(_section(controller));
      await tester.pumpAndSettle();

      final group = find.byType(SettingsGroup);
      expect(
        find.descendant(
          of: group,
          matching: find.byIcon(Icons.info_outline_rounded),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: group,
          matching: find.byIcon(Icons.warning_amber_rounded),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: group,
          matching: find.byIcon(Icons.error_outline_rounded),
        ),
        findsOneWidget,
      );

      final filterGroup = find.byKey(const ValueKey('log-filter-group'));
      await tester.ensureVisible(filterGroup);
      await tester.tap(
        find.descendant(
          of: filterGroup,
          matching: find.text(controller.strings.onlyIssues),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.text(controller.strings.logEmptyIssues), findsOneWidget);
    },
  );
}
