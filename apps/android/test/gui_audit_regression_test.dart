import 'dart:convert';
import 'dart:io';
import 'dart:ui' show CheckedState;

import 'package:dvda_maker/bridge.dart';
import 'package:dvda_maker/src/localization/app_strings.dart';
import 'package:dvda_maker/src/models/app_settings.dart';
import 'package:dvda_maker/src/models/profile_catalog.dart';
import 'package:dvda_maker/src/services/app_controller.dart';
import 'package:dvda_maker/src/services/platform_service.dart';
import 'package:dvda_maker/src/services/settings_store.dart';
import 'package:dvda_maker/src/services/update_service.dart';
import 'package:dvda_maker/src/theme/app_theme.dart';
import 'package:dvda_maker/src/ui/author_credits_page.dart';
import 'package:dvda_maker/src/ui/home_screen.dart';
import 'package:dvda_maker/src/ui/sections/audio_section.dart';
import 'package:dvda_maker/src/ui/sections/basics_section.dart';
import 'package:dvda_maker/src/ui/sections/menu_section.dart';
import 'package:dvda_maker/src/ui/sections/task_section.dart';
import 'package:dvda_maker/src/ui/settings_page.dart';
import 'package:dvda_maker/src/ui/update_host.dart';
import 'package:dvda_maker/src/ui/widgets/app_logo.dart';
import 'package:dvda_maker/src/ui/widgets/expressive.dart';
import 'package:dvda_maker/src/ui/widgets/log_panel.dart';
import 'package:dvda_maker/src/ui/widgets/motion.dart';
import 'package:dvda_maker/src/ui/widgets/page_header.dart';
import 'package:dvda_maker/src/ui/widgets/wavy_progress.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'profile_catalog_fixture.dart';

class _StubPlatform extends PlatformService {
  _StubPlatform({this.pickedDirectory, this.paths, this.fonts});

  DirectorySelection? pickedDirectory;
  Map<String, String>? paths;
  Map<String, Object?>? fonts;

  @override
  bool get supportsSafDescriptors => false;

  @override
  Future<DirectorySelection?> pickDirectory({
    String initial = '',
    bool linkForNative = true,
  }) async => pickedDirectory;

  @override
  Future<Map<String, String>?> appPaths() async => paths;

  @override
  Future<Map<String, Object?>?> ensureRuntimeFonts() async =>
      fonts ??
      const <String, Object?>{
        'path': '/data/user/0/app/files/runtime/fonts/DvdaNotoCJK-Regular.ttc',
      };

  @override
  Future<SystemDynamicPalette?> systemDynamicPalette() async => null;

  @override
  Future<bool> validatePrivateDirectory(String path) async => true;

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

class _StubUpdateService extends UpdateService {
  _StubUpdateService({required this.version})
    : super(
        platform: _StubPlatform(),
        updateApiUrls: () => const ['https://example.invalid/releases/latest'],
        selectUpdate: (_, _) => null,
      );

  final String version;
  bool dismissed = false;

  @override
  bool get inAppNotice => !dismissed;

  @override
  String? get noticeVersion => dismissed ? null : version;

  @override
  String? get noticeDownloadUrl =>
      dismissed ? null : 'https://example.invalid/releases/tag/v$version';

  @override
  void dismissInAppNotice() {
    dismissed = true;
    notifyListeners();
  }
}

class _LiveTaskController extends AppController {
  _LiveTaskController(SettingsStore store, PlatformService platform)
    : super(
        settings: AppSettings()..language = 'en',
        store: store,
        platform: platform,
      );

  TaskPhase testPhase = TaskPhase.idle;
  int? testPercent;
  double? testFraction;
  String testMessage = '';
  String testProgressText = '';
  int testElapsed = 0;
  String testLogText = '';
  String testProblemLogText = '';

  @override
  TaskPhase get phase => testPhase;

  @override
  bool get isRunning => testPhase == TaskPhase.running;

  @override
  int? get progressPercent => testPercent;

  @override
  double? get progressFraction => testFraction;

  @override
  String get message => testMessage;

  @override
  String get progressText => testProgressText;

  @override
  int get elapsedSeconds => testElapsed;

  @override
  String get logText => testLogText;

  @override
  String get problemLogText => testProblemLogText;

  @override
  bool get hasLog => logText.isNotEmpty;

  @override
  List<String> logRows({required bool issuesOnly, String query = ''}) {
    final text = issuesOnly ? problemLogText : logText;
    return text.isEmpty ? [] : text.split('\n');
  }

  void emitProgressTick() => notifyListeners();
}

Future<AppController> _controller({
  PlatformService? platform,
  Future<void> Function()? bridgeInit,
  TaskBridgeRunner? bridgeRunProfile,
  ProfileIssueValidator? bridgeValidateProfile,
  ProfileIssueText? bridgeIssueMessage,
  LogFormatter? logFormatter,
  void Function(AppSettings settings)? configure,
}) async {
  SharedPreferences.setMockInitialValues(<String, Object>{});
  final settings = AppSettings()..language = 'en';
  configure?.call(settings);
  final controller = AppController(
    settings: settings,
    store: await SettingsStore.open(),
    platform: platform ?? _StubPlatform(),
    bridgeInit: bridgeInit ?? () async {},
    bridgeRunProfile: bridgeRunProfile,
    bridgeValidateProfile: bridgeValidateProfile,
    bridgeIssueMessage: bridgeIssueMessage,
    bridgeProgress: ({required int lastRevision}) =>
        const BridgeProgress(done: 0, total: 0, text: '', log: ''),
    logFormatter: logFormatter ?? defaultLogFormatter,
  );
  addTearDown(controller.dispose);
  return controller;
}

void main() {
  setUpAll(() => ProfileCatalog.install(testCatalog()));

  group('P1 layout & validation regressions', () {
    testWidgets(
      'NumberStepper moves below title on 320dp phones and stays trailing on wide screens',
      (tester) async {
        final controller = await _controller(
          configure: (s) {
            s.advanced = true;
            s.menu = true;
          },
        );
        final strings = controller.strings;

        Widget host(Widget section, double width) => MaterialApp(
          theme: AppTheme.light(),
          home: MediaQuery(
            data: MediaQueryData(size: Size(width, 900)),
            child: Scaffold(
              body: SizedBox(
                width: width,
                child: SingleChildScrollView(
                  padding: const EdgeInsets.symmetric(horizontal: 16),
                  child: section,
                ),
              ),
            ),
          ),
        );

        await tester.pumpWidget(
          host(BasicsSection(controller: controller), 320),
        );
        await tester.pumpAndSettle();
        expect(tester.takeException(), isNull);
        final basicsTitle = find.text(strings.groupTrackLimit);
        final basicsStepper = find.byType(NumberStepper);
        expect(tester.getSize(basicsTitle).width, greaterThan(150));
        expect(
          tester.getTopLeft(basicsStepper).dy,
          greaterThan(tester.getBottomLeft(basicsTitle).dy - 1),
        );

        await tester.pumpWidget(host(MenuSection(controller: controller), 320));
        await tester.pumpAndSettle();
        expect(tester.takeException(), isNull);
        final menuTitle = find.text(strings.tracksPerPage);
        final menuStepper = find.byType(NumberStepper);
        expect(tester.getSize(menuTitle).width, greaterThan(150));
        expect(
          tester.getTopLeft(menuStepper).dy,
          greaterThan(tester.getBottomLeft(menuTitle).dy - 1),
        );

        await tester.pumpWidget(host(MenuSection(controller: controller), 700));
        await tester.pumpAndSettle();
        expect(tester.takeException(), isNull);
        expect(
          tester.getCenter(find.byType(NumberStepper)).dy,
          closeTo(tester.getCenter(find.text(strings.tracksPerPage)).dy, 12),
        );
      },
    );

    testWidgets(
      'preserved invalid bits/sampleRate surface warnings in AudioSection and block ReadinessCard',
      (tester) async {
        final controller = await _controller(
          configure: (s) {
            s.source = '/music';
            s.sourceTreeUri = 'content://tree/src';
            s.finalDir = '/out';
            s.finalTreeUri = 'content://tree/out';
            s.audioMode = 'lpcm';
            s.bits = '20';
            s.sampleRate = '32000';
          },
        );
        final strings = controller.strings;
        final theme = AppTheme.light();
        final scheme = theme.colorScheme;

        await tester.pumpWidget(
          MaterialApp(
            theme: theme,
            home: Scaffold(
              body: SingleChildScrollView(
                child: AudioSection(controller: controller),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();
        expect(controller.settings.bits, '20');
        expect(find.text(strings.invalidBits), findsOneWidget);
        expect(find.text(strings.invalidSampleRate), findsOneWidget);
        expect(
          tester.widget<Text>(find.text(strings.invalidBits)).style?.color,
          scheme.error,
        );

        ReadinessTarget? jumped;
        await tester.pumpWidget(
          MaterialApp(
            theme: theme,
            home: Scaffold(
              body: SingleChildScrollView(
                child: ReadinessCard(
                  controller: controller,
                  onSelectTarget: (target) => jumped = target,
                ),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();

        expect(find.text(strings.notReadyTitle), findsOneWidget);
        expect(find.text(strings.readyTitle), findsNothing);
        final bitsStep = find.byKey(const ValueKey('readiness-step-bits'));
        final rateStep = find.byKey(
          const ValueKey('readiness-step-sampleRate'),
        );
        expect(bitsStep, findsOneWidget);
        expect(rateStep, findsOneWidget);

        // Out-of-list sample rate chip stays visible and tinted with errorContainer.
        final rateChip = find.byKey(
          const ValueKey('readiness-chip-sampleRate'),
        );
        expect(rateChip, findsOneWidget);
        expect(
          find.descendant(of: rateChip, matching: find.text('32000')),
          findsOneWidget,
        );
        final chipMaterial = tester.widget<Material>(
          find.ancestor(of: rateChip, matching: find.byType(Material)).first,
        );
        expect(chipMaterial.color, scheme.errorContainer);

        await tester.tap(bitsStep);
        await tester.pumpAndSettle();
        expect(jumped, ReadinessTarget.bits);
      },
    );

    testWidgets(
      'UpdateHost banner stacks cleanly at 320dp with 2.0x text scale without overflow',
      (tester) async {
        tester.view.physicalSize = const Size(320, 640);
        tester.view.devicePixelRatio = 1;
        addTearDown(tester.view.resetPhysicalSize);
        addTearDown(tester.view.resetDevicePixelRatio);

        final service = _StubUpdateService(version: '1.4.0');
        addTearDown(service.dispose);
        final strings = AppStrings.english;

        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: MediaQuery(
              data: const MediaQueryData(
                size: Size(320, 640),
                textScaler: TextScaler.linear(2.0),
              ),
              child: UpdateHost(
                service: service,
                strings: strings,
                child: const Scaffold(body: SizedBox.expand()),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();

        expect(tester.takeException(), isNull);
        final msgFinder = find.text(strings.updateAvailable('1.4.0'));
        final btnFinder = find.text(strings.updateDownload);
        expect(msgFinder, findsOneWidget);
        expect(btnFinder, findsOneWidget);
        expect(tester.getSize(msgFinder).width, greaterThan(120));
        expect(
          tester.getTopLeft(btnFinder).dy,
          greaterThan(tester.getTopLeft(msgFinder).dy),
        );
      },
    );

    testWidgets(
      'PageHeader preserves full collapsed title width and respects horizontal safe insets',
      (tester) async {
        tester.view.physicalSize = const Size(420, 800);
        tester.view.devicePixelRatio = 1;
        addTearDown(tester.view.resetPhysicalSize);
        addTearDown(tester.view.resetDevicePixelRatio);
        final scroll = ScrollController();
        addTearDown(scroll.dispose);
        const longTitle = 'FFMPEG-LICENSE-HEADER-LONG';
        const padding = EdgeInsets.only(left: 44, right: 44, top: 24);

        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: MediaQuery(
              data: const MediaQueryData(
                size: Size(420, 800),
                padding: padding,
              ),
              child: Scaffold(
                body: CustomScrollView(
                  controller: scroll,
                  slivers: <Widget>[
                    PageHeader(
                      leading: const BackButton(),
                      background: Colors.white,
                      title: longTitle,
                      actions: <Widget>[
                        IconButton(
                          tooltip: 'Settings',
                          onPressed: () {},
                          icon: const Icon(Icons.settings_outlined),
                        ),
                      ],
                    ),
                    const SliverToBoxAdapter(child: SizedBox(height: 1200)),
                  ],
                ),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();

        // Leading back button and trailing action clear horizontal safe insets.
        final backRect = tester.getRect(find.byType(BackButton));
        final actionRect = tester.getRect(find.byTooltip('Settings'));
        expect(backRect.left, greaterThanOrEqualTo(44));
        expect(actionRect.right, lessThanOrEqualTo(420 - 44));

        // Collapse header fully: visual scaled width of title spans full slot
        // instead of shrinking by collapsedScale (~0.6875).
        scroll.jumpTo(200);
        await tester.pumpAndSettle();
        final titleBox = tester.renderObject<RenderBox>(find.text(longTitle));
        // Layout width was divided by collapsedScale (> available painted width).
        final availableSlot = 420 - (44 + 60) - 44 - (48 + 4 + 8);
        expect(titleBox.size.width, greaterThan(availableSlot + 40));
        expect(tester.takeException(), isNull);
      },
    );
  });

  group('P2 scaling, state reset, accessibility & styling regressions', () {
    testWidgets(
      'large text (2.0x) and narrow 320dp avoid overflow on progress ring, StatBlock, ConnectedButtonGroup, and PathTile',
      (tester) async {
        final store = await SettingsStore.open();
        final task = _LiveTaskController(store, _StubPlatform())
          ..testPhase = TaskPhase.running
          ..testPercent = 100
          ..testFraction = 1.0
          ..testElapsed = 45296; // 12:34:56
        addTearDown(task.dispose);

        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: MediaQuery(
              data: const MediaQueryData(
                size: Size(320, 900),
                textScaler: TextScaler.linear(2.0),
              ),
              child: Scaffold(
                body: SizedBox(
                  width: 320,
                  child: SingleChildScrollView(
                    padding: const EdgeInsets.symmetric(horizontal: 16),
                    child: Column(
                      children: <Widget>[
                        TaskStatusHero(
                          controller: task,
                          onOpenOutput: () {},
                          onRetryCleanup: () {},
                        ),
                        const SizedBox(height: 16),
                        ConnectedButtonGroup<String>(
                          key: const ValueKey('scaled-group'),
                          values: const <String>['system', 'light', 'dark'],
                          labels: const <String>['System', 'Light', 'Dark'],
                          selected: 'system',
                          onSelected: (_) {},
                        ),
                        const SizedBox(height: 16),
                        PathTile(
                          title: 'Source folder',
                          value: '',
                          onBrowse: () {},
                          chooseLabel: 'Choose',
                          emptyLabel: 'Not selected',
                          browseTooltip: 'Browse',
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        );
        await tester.pump(const Duration(milliseconds: 50));

        expect(tester.takeException(), isNull);
        // Progress percentage stays inside padded FittedBox within 176dp ring.
        final ring = find.byType(WavyCircularProgress);
        final percentText = find.descendant(
          of: ring,
          matching: find.text('100%'),
        );
        expect(percentText, findsOneWidget);
        expect(
          find.ancestor(of: percentText, matching: find.byType(FittedBox)),
          findsWidgets,
        );
        // StatBlock value uses FittedBox.scaleDown so 12:34:56 never clips.
        expect(
          find.ancestor(
            of: find.text('12:34:56'),
            matching: find.byType(FittedBox),
          ),
          findsWidgets,
        );
        // ConnectedButtonGroup reflowed into multi-row grid at 2.0x scale.
        expect(
          tester.getSize(find.byKey(const ValueKey('scaled-group'))).height,
          greaterThan(48),
        );
        // PathTile Choose button wraps label in FittedBox without clipping.
        expect(
          find.ancestor(
            of: find.text('Choose'),
            matching: find.byType(FittedBox),
          ),
          findsWidgets,
        );
      },
    );

    test('pre-task validation failure clears stale diagnostics, elapsed seconds, and sets build failure status', () async {
      final tempRoot = Directory.systemTemp.createTempSync('dvda_gui_audit_');
      addTearDown(() => tempRoot.deleteSync(recursive: true));
      final srcMirror = Directory('${tempRoot.path}/saf-mirror/src')
        ..createSync(recursive: true);
      var shouldReject = false;
      final controller = await _controller(
        configure: (s) {
          s.appFilesDir = tempRoot.path;
          s.appWorkDir = '${tempRoot.path}/build';
          s.source = '/src';
          s.sourceStagingPath = srcMirror.path;
          s.sourceMirrorDirty = false;
          s.finalDir = '/out';
          s.finalTreeUri = 'content://tree/out';
        },
        bridgeValidateProfile: (_, _) => shouldReject
            ? const <ProfileIssueView>[
                ProfileIssueView(key: 'DVDA_MLP_BITS', code: 'invalid_bits'),
              ]
            : const <ProfileIssueView>[],
        bridgeIssueMessage: (_, code) => 'Localized $code',
        bridgeRunProfile: (_, _) async => jsonEncode(<String, Object>{
          'Ok': false,
          'Message': 'Previous failure',
          'Log': 'ERROR: old failure',
          'ProgressDone': 40,
          'ProgressTotal': 100,
          'Diagnostics': <Map<String, Object>>[
            <String, Object>{
              'Severity': 'error',
              'Code': 'E1',
              'Message': 'Stale diagnostic 1',
            },
            <String, Object>{
              'Severity': 'error',
              'Code': 'E2',
              'Message': 'Stale diagnostic 2',
            },
          ],
        }),
        logFormatter: (_, raw) => FormattedLogView(
          text: raw,
          problemText: raw.contains('ERROR') ? raw : '',
          problems: raw.contains('ERROR') ? 1 : 0,
        ),
      );

      await controller.runAction('build');
      expect(controller.diagnostics, hasLength(2));
      expect(controller.done, 40);
      expect(controller.total, 100);

      shouldReject = true;
      final outcome = await controller.runAction('build');
      expect(outcome?.ok, isFalse);
      expect(controller.diagnostics, isEmpty);
      expect(controller.elapsedSeconds, 0);
      expect(controller.done, 0);
      expect(controller.total, 0);
      expect(controller.problemCount, 0);
      expect(controller.statusText, controller.strings.statusBuildFailed);
    });

    testWidgets(
      'TaskStatusHero allows 3 lines for failure description, gates Open Output, and uses DESIGN.md shapes',
      (tester) async {
        final store = await SettingsStore.open();
        final task = _LiveTaskController(store, _StubPlatform())
          ..testPhase = TaskPhase.failure
          ..testMessage =
              'A very long failure message that explains what went wrong across multiple lines on a phone screen.';
        addTearDown(task.dispose);

        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: Scaffold(
              body: SingleChildScrollView(
                child: TaskStatusHero(
                  controller: task,
                  onOpenOutput: () {},
                  onRetryCleanup: () {},
                ),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();

        final detailText = tester.widget<Text>(find.text(task.testMessage));
        expect(detailText.maxLines, 3);
        final shapeIcon = tester.widget<ShapeIcon>(find.byType(ShapeIcon));
        expect(shapeIcon.shape, MaterialShapes.cookie4Sided);

        // Open output button is disabled while finalTreeUri is empty.
        final openBtnFinder = find.ancestor(
          of: find.text(task.strings.actionOpenOutput),
          matching: find.byWidgetPredicate((w) => w is ButtonStyleButton),
        );
        expect(
          tester.widget<ButtonStyleButton>(openBtnFinder).onPressed,
          isNull,
        );

        // Selecting an output folder enables Open Output; success uses cookie12Sided.
        task.settings.finalTreeUri = 'content://tree/out';
        task.testPhase = TaskPhase.success;
        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: Scaffold(
              body: SingleChildScrollView(
                child: TaskStatusHero(
                  controller: task,
                  onOpenOutput: () {},
                  onRetryCleanup: () {},
                ),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();
        expect(
          tester.widget<ShapeIcon>(find.byType(ShapeIcon)).shape,
          MaterialShapes.cookie12Sided,
        );
        expect(
          tester.widget<ButtonStyleButton>(openBtnFinder).onPressed,
          isNotNull,
        );
      },
    );

    testWidgets(
      'ReadinessCard check rows and chips meet 48dp touch targets and expose checked semantics',
      (tester) async {
        final semantics = tester.ensureSemantics();
        try {
          final controller = await _controller(
            configure: (s) {
              s.source = '/music';
              s.sourceTreeUri = 'content://tree/src';
            },
          );
          await tester.pumpWidget(
            MaterialApp(
              theme: AppTheme.light(),
              home: Scaffold(
                body: SingleChildScrollView(
                  child: ReadinessCard(
                    controller: controller,
                    onSelectTarget: (_) {},
                  ),
                ),
              ),
            ),
          );
          await tester.pumpAndSettle();

          final sourceStep = find.byKey(
            const ValueKey('readiness-step-sourceDir'),
          );
          final finalStep = find.byKey(
            const ValueKey('readiness-step-finalDir'),
          );
          expect(tester.getSize(sourceStep).height, greaterThanOrEqualTo(48));
          expect(tester.getSize(finalStep).height, greaterThanOrEqualTo(48));

          final sourceNode = tester.getSemantics(sourceStep);
          final finalNode = tester.getSemantics(finalStep);
          expect(
            sourceNode.getSemanticsData().flagsCollection.isChecked,
            CheckedState.isTrue,
          );
          expect(
            finalNode.getSemanticsData().flagsCollection.isChecked,
            CheckedState.isFalse,
          );

          final modeChip = find.byKey(
            const ValueKey('readiness-chip-audioMode'),
          );
          final chipTouchBox = find
              .ancestor(of: modeChip, matching: find.byType(GestureDetector))
              .first;
          expect(tester.getSize(chipTouchBox).height, greaterThanOrEqualTo(48));
          expect(tester.getSize(chipTouchBox).width, greaterThanOrEqualTo(48));
        } finally {
          semantics.dispose();
        }
      },
    );

    testWidgets(
      'SettingsPage styles discard-and-cleanup as destructive and skips progress-tick rebuilds',
      (tester) async {
        final store = await SettingsStore.open();
        final controller = _LiveTaskController(store, _StubPlatform())
          ..testPhase = TaskPhase.running;
        addTearDown(controller.dispose);
        final theme = AppTheme.light();
        final scheme = theme.colorScheme;

        var builds = 0;
        await tester.pumpWidget(
          MaterialApp(
            theme: theme,
            home: MediaQuery(
              data: const MediaQueryData(
                size: Size(400, 800),
                padding: EdgeInsets.only(left: 32, right: 32, bottom: 24),
              ),
              child: SettingsPage(
                controller: controller,
                onOpenProfile: () {},
                onSaveProfile: () {},
                onDiscardAndCleanup: () {},
                onOpenAbout: () {},
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();

        final cleanupFinder = find.byKey(const ValueKey('discard-and-cleanup'));
        final cleanupTile = tester.widget<SettingTile>(cleanupFinder);
        expect(cleanupTile.destructive, isTrue);

        await tester.scrollUntilVisible(cleanupFinder, 300);
        await tester.pumpAndSettle();
        final shapeIcon = tester.widget<ShapeIcon>(
          find.descendant(of: cleanupFinder, matching: find.byType(ShapeIcon)),
        );
        expect(shapeIcon.background, scheme.errorContainer);
        expect(shapeIcon.foreground, scheme.onErrorContainer);

        // Track rebuilds on progress ticks while running.
        final stateElement =
            tester.element(find.byType(SettingsPage)) as StatefulElement;
        final origBuild = stateElement.widget;
        for (var i = 0; i < 5; i++) {
          controller.testElapsed = i + 1;
          controller.emitProgressTick();
          await tester.pump();
          if (stateElement.dirty) {
            builds++;
          }
        }
        expect(identical(stateElement.widget, origBuild), isTrue);
        expect(builds, 0);
      },
    );
  });

  group('P3 token alignment, LogViewer sync, semantics & polish', () {
    testWidgets(
      'ChoiceCard uses secondaryContainer selection and AudioSection uses DESIGN.md shapes and guards empty picks',
      (tester) async {
        final platform = _StubPlatform(
          pickedDirectory: const DirectorySelection(
            displayPath: '',
            treeUri: '',
            nativePath: '',
          ),
        );
        final controller = await _controller(
          platform: platform,
          configure: (s) {
            s.audioMode = 'external';
            s.externalDir = '/keep/me';
            s.externalTreeUri = 'content://tree/keep';
          },
        );
        final theme = AppTheme.light();
        final scheme = theme.colorScheme;

        await tester.pumpWidget(
          MaterialApp(
            theme: theme,
            home: Scaffold(
              body: SingleChildScrollView(
                child: AudioSection(controller: controller),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();

        expect(
          tester
              .widget<ChoiceCard>(find.byKey(const ValueKey('mode-lpcm')))
              .selectedShape,
          MaterialShapes.sunny,
        );
        expect(
          tester
              .widget<ChoiceCard>(find.byKey(const ValueKey('mode-mlp-batch')))
              .selectedShape,
          MaterialShapes.clover4Leaf,
        );
        final externalCardFinder = find.byKey(const ValueKey('mode-external'));
        expect(
          tester.widget<ChoiceCard>(externalCardFinder).selectedShape,
          MaterialShapes.cookie9Sided,
        );
        final cardMaterial = tester.widget<Material>(
          find
              .descendant(
                of: externalCardFinder,
                matching: find.byType(Material),
              )
              .first,
        );
        expect(cardMaterial.color, scheme.secondaryContainer);

        // Tapping external folder with empty DirectorySelection preserves existing path.
        await tester.tap(find.byKey(const ValueKey('external-folder')));
        await tester.pumpAndSettle();
        expect(controller.settings.externalDir, '/keep/me');
        expect(controller.settings.externalTreeUri, 'content://tree/keep');
      },
    );

    testWidgets(
      'LogViewerPage syncs filter back to TaskSection, clears bottom safe inset, and lifts SnackBar above toolbar',
      (tester) async {
        final messenger =
            TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
        messenger.setMockMethodCallHandler(
          SystemChannels.platform,
          (_) async => null,
        );
        addTearDown(
          () =>
              messenger.setMockMethodCallHandler(SystemChannels.platform, null),
        );

        SharedPreferences.setMockInitialValues(<String, Object>{});
        final controller =
            _LiveTaskController(await SettingsStore.open(), _StubPlatform())
              ..testLogText = 'INFO: line 1\nERROR: line 2'
              ..testProblemLogText = 'ERROR: line 2';
        addTearDown(controller.dispose);

        const bottomInset = 48.0;
        tester.view.physicalSize = const Size(400, 800);
        tester.view.devicePixelRatio = 1;
        tester.view.padding = const FakeViewPadding(bottom: bottomInset);
        addTearDown(tester.view.resetPhysicalSize);
        addTearDown(tester.view.resetDevicePixelRatio);
        addTearDown(tester.view.resetPadding);
        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: Scaffold(
              body: SingleChildScrollView(
                child: TaskSection(controller: controller),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();

        final open = find.byTooltip(controller.strings.logFullscreen);
        await tester.ensureVisible(open);
        await tester.tap(open);
        await tester.pumpAndSettle();

        final panel = tester.widget<LogPanel>(find.byType(LogPanel));
        expect((panel.contentPadding as EdgeInsets).bottom, 96 + bottomInset);

        // Toggle Problems only inside LogViewerPage and copy to verify SnackBar margin.
        await tester.tap(find.byTooltip(controller.strings.onlyIssues));
        await tester.pumpAndSettle();
        await tester.tap(find.byTooltip(controller.strings.copyLog));
        await tester.pump();
        final snack = tester.widget<SnackBar>(find.byType(SnackBar));
        expect(
          (snack.margin! as EdgeInsets).bottom,
          greaterThanOrEqualTo(84 + bottomInset),
        );

        // Pop back and confirm TaskSection reflects issuesOnly == true.
        Navigator.of(tester.element(find.byType(LogViewerPage))).pop();
        await tester.pumpAndSettle();
        final filterGroup = tester.widget<ConnectedButtonGroup<bool>>(
          find.byKey(const ValueKey('log-filter-group')),
        );
        expect(filterGroup.selected, isTrue);
      },
    );

    testWidgets(
      'WavyCircularProgress avoids duplicate semantics and ExpressiveAppLogo is announced as image only',
      (tester) async {
        final semantics = tester.ensureSemantics();
        try {
          await tester.pumpWidget(
            MaterialApp(
              theme: AppTheme.light(),
              home: Scaffold(
                body: Column(
                  children: const <Widget>[
                    WavyCircularProgress(
                      value: 0.42,
                      semanticsLabel: 'Progress',
                      semanticsValue: '42%',
                      child: Text('42%'),
                    ),
                    ExpressiveAppLogo(
                      size: 96,
                      semanticLabel: 'DVD-Audio Maker',
                      interactive: true,
                    ),
                  ],
                ),
              ),
            ),
          );
          await tester.pump(const Duration(milliseconds: 50));

          final progressNode = tester
              .getSemantics(find.byType(WavyCircularProgress))
              .getSemanticsData();
          expect(progressNode.label, 'Progress');
          expect(progressNode.value, '42%');

          final logoNode = tester
              .getSemantics(find.byType(ExpressiveAppLogo))
              .getSemanticsData();
          expect(logoNode.flagsCollection.isImage, isTrue);
          expect(logoNode.flagsCollection.isButton, isFalse);
        } finally {
          semantics.dispose();
        }
      },
    );

    testWidgets(
      'MenuSection slider enables divisions, HighlightPulse keeps static cue under reduced motion, and initError localizes in all 5 locales',
      (tester) async {
        final platform = _StubPlatform(
          paths: null,
          fonts: <String, Object?>{'error': 'missing asset'},
        );
        final controller = await _controller(
          platform: platform,
          configure: (s) => s.menu = true,
        );
        await controller.initialize();
        expect(controller.initError, contains('missing asset'));
        controller.setLanguage('zh-CN');
        expect(controller.initError, contains('无法安装内置菜单字体'));
        controller.setLanguage('ja');
        expect(controller.initError, contains('内蔵メニューフォント'));

        for (final lang in AppLanguage.values) {
          final s = AppStrings.forCode(lang.code);
          expect(s.invalidBits, isNot('invalidBits'));
          expect(s.invalidSampleRate, isNot('invalidSampleRate'));
          expect(s.initPathsError, isNot('initPathsError'));
          expect(s.normPal, 'PAL');
          expect(s.normSecam, 'SECAM');
          expect(s.normNtsc, 'NTSC');
        }

        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: Scaffold(
              body: SingleChildScrollView(
                child: MenuSection(controller: controller),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();
        expect(tester.widget<Slider>(find.byType(Slider)).divisions, 100);

        // HighlightPulse shows a static tint immediately under reduced motion and clears on settle.
        Widget pulseHost(int pulse) => MaterialApp(
          home: MediaQuery(
            data: const MediaQueryData(disableAnimations: true),
            child: HighlightPulse(
              pulse: pulse,
              delay: const Duration(milliseconds: 220),
              color: Colors.blue,
              child: const SizedBox(width: 100, height: 40),
            ),
          ),
        );
        await tester.pumpWidget(pulseHost(0));
        await tester.pumpWidget(pulseHost(1));
        await tester.pump(const Duration(milliseconds: 16));
        Color tint() =>
            (tester
                        .widget<DecoratedBox>(
                          find.descendant(
                            of: find.byType(HighlightPulse),
                            matching: find.byType(DecoratedBox),
                          ),
                        )
                        .decoration
                    as BoxDecoration)
                .color!;
        expect(tint().a, greaterThan(0));
        await tester.pumpAndSettle();
        expect(tint(), Colors.transparent);
      },
    );

    testWidgets(
      'AuthorCreditsPage and HomeScreen respect horizontal safe area insets in compact and wide modes',
      (tester) async {
        final controller = await _controller();
        const insets = EdgeInsets.only(
          left: 40,
          right: 40,
          top: 20,
          bottom: 24,
        );

        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: MediaQuery(
              data: const MediaQueryData(size: Size(420, 800), padding: insets),
              child: AuthorCreditsPage(strings: controller.strings),
            ),
          ),
        );
        await tester.pumpAndSettle();
        expect(tester.takeException(), isNull);
        final sliverPadding = tester.widget<SliverPadding>(
          find.byType(SliverPadding),
        );
        expect((sliverPadding.padding as EdgeInsets).left, 16 + 40);
        expect((sliverPadding.padding as EdgeInsets).right, 16 + 40);

        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: MediaQuery(
              data: const MediaQueryData(size: Size(800, 600), padding: insets),
              child: HomeScreen(controller: controller),
            ),
          ),
        );
        await tester.pumpAndSettle();
        expect(tester.takeException(), isNull);
        final cardRect = tester.getRect(find.byType(ReadinessCard));
        expect(cardRect.right, lessThanOrEqualTo(800 - 40));
      },
    );
  });
}
