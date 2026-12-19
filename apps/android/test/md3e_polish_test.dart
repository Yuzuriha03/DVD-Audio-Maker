import 'dart:convert';
import 'dart:io';

import 'package:dvda_maker/bridge.dart';
import 'package:dvda_maker/src/app.dart';
import 'package:dvda_maker/src/models/app_settings.dart';
import 'package:dvda_maker/src/models/profile_catalog.dart';
import 'package:dvda_maker/src/services/app_controller.dart';
import 'package:dvda_maker/src/services/platform_service.dart';
import 'package:dvda_maker/src/services/settings_store.dart';
import 'package:dvda_maker/src/theme/app_theme.dart';
import 'package:dvda_maker/src/ui/author_credits_page.dart';
import 'package:dvda_maker/src/ui/home_screen.dart';
import 'package:dvda_maker/src/ui/sections/basics_section.dart';
import 'package:dvda_maker/src/ui/sections/task_section.dart';
import 'package:dvda_maker/src/ui/settings_page.dart';
import 'package:dvda_maker/src/ui/widgets/app_logo.dart';
import 'package:dvda_maker/src/ui/widgets/expressive.dart';
import 'package:dvda_maker/src/ui/widgets/expressive_navigation.dart';
import 'package:dvda_maker/src/ui/widgets/log_panel.dart';
import 'package:dvda_maker/src/ui/widgets/page_header.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'profile_catalog_fixture.dart';

const String _stubFilesDir = '/data/user/0/com.dvda.maker/files';
const String _stubBuildDir = '/data/user/0/com.dvda.maker/files/build';
const String _stubSourceMirror =
    '/data/user/0/com.dvda.maker/files/saf-mirror/source';

class _StubPlatform extends PlatformService {
  @override
  bool get supportsSafDescriptors => false;

  @override
  Future<Map<String, String>?> appPaths() async => <String, String>{
    'filesDir': _stubFilesDir,
    'buildDir': _stubBuildDir,
  };

  @override
  Future<Map<String, Object?>?> ensureRuntimeFonts() async => <String, Object?>{
    'path': '$_stubFilesDir/runtime/fonts/DvdaNotoCJK-Regular.ttc',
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
        nativePath: _stubSourceMirror,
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
  }) async => true;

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

Future<AppController> _createController({
  PlatformService? platform,
  TaskBridgeRunner? bridgeRunProfile,
  LogFormatter? logFormatter,
  void Function(AppSettings)? configure,
}) async {
  SharedPreferences.setMockInitialValues(<String, Object>{});
  final settings = AppSettings()..language = 'en';
  configure?.call(settings);
  return AppController(
    settings: settings,
    store: await SettingsStore.open(),
    platform: platform ?? _StubPlatform(),
    bridgeRunProfile: bridgeRunProfile,
    bridgeValidateProfile: (_, _) => const <ProfileIssueView>[],
    bridgeIssueMessage: (_, code) => code,
    logFormatter:
        logFormatter ??
        (String _, String raw) =>
            FormattedLogView(text: raw, problemText: '', problems: 0),
  );
}

String _hexRgb(Color color) {
  final rgb = color.toARGB32() & 0x00FFFFFF;
  return '#${rgb.toRadixString(16).padLeft(6, '0').toUpperCase()}';
}

({Directory androidDir, Directory repoRoot}) _resolveDirectories() {
  final cwd = Directory.current;
  final androidDir = File('${cwd.path}/pubspec.yaml').existsSync()
      ? cwd
      : Directory('${cwd.path}/apps/android');
  final repoRoot = androidDir.parent.parent;
  return (androidDir: androidDir, repoRoot: repoRoot);
}

Map<String, Object?> _parseYamlMap(List<String> lines) {
  final root = <String, Object?>{};
  final stack = <({int indent, Map<String, Object?> map})>[
    (indent: -1, map: root),
  ];

  for (var i = 0; i < lines.length; i++) {
    final raw = lines[i];
    final trimmed = raw.trim();
    if (trimmed.isEmpty || trimmed.startsWith('#')) {
      continue;
    }
    final indent = raw.length - raw.trimLeft().length;
    while (stack.length > 1 && indent <= stack.last.indent) {
      stack.removeLast();
    }
    final colon = trimmed.indexOf(':');
    if (colon <= 0) {
      continue;
    }
    final key = trimmed.substring(0, colon).trim();
    final rest = trimmed.substring(colon + 1).trim();

    if (rest == '>' || rest == '|') {
      final buffer = StringBuffer();
      var j = i + 1;
      while (j < lines.length) {
        final nextRaw = lines[j];
        final nextTrimmed = nextRaw.trim();
        final nextIndent = nextRaw.length - nextRaw.trimLeft().length;
        if (nextTrimmed.isNotEmpty && nextIndent <= indent) {
          break;
        }
        if (nextTrimmed.isNotEmpty) {
          if (buffer.isNotEmpty) {
            buffer.write(' ');
          }
          buffer.write(nextTrimmed);
        }
        j++;
      }
      i = j - 1;
      stack.last.map[key] = buffer.toString();
      continue;
    }

    if (rest.isEmpty) {
      final child = <String, Object?>{};
      stack.last.map[key] = child;
      stack.add((indent: indent, map: child));
      continue;
    }

    var scalar = rest;
    if ((scalar.startsWith('"') && scalar.endsWith('"')) ||
        (scalar.startsWith("'") && scalar.endsWith("'"))) {
      scalar = scalar.substring(1, scalar.length - 1);
    }
    stack.last.map[key] = scalar;
  }
  return root;
}

Object? _lookupYamlPath(Map<String, Object?> root, String path) {
  Object? current = root;
  for (final segment in path.split('.')) {
    if (current is! Map<String, Object?> || !current.containsKey(segment)) {
      return null;
    }
    current = current[segment];
  }
  return current;
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() => ProfileCatalog.install(testCatalog()));
  setUp(AppBridge.resetInitializationForTests);

  group('Vibrant theme & 5-seed Material You palette', () {
    test('AppTheme uses DynamicSchemeVariant.vibrant, w800 editorial headlines, and 20dp rounded menuTheme', () {
      final lightTheme = AppTheme.light();
      final tonalSpot = ColorScheme.fromSeed(
        seedColor: AppTheme.brandSeed,
        brightness: Brightness.light,
      );
      final explicitVibrant = ColorScheme.fromSeed(
        seedColor: AppTheme.brandSeed,
        brightness: Brightness.light,
        dynamicSchemeVariant: DynamicSchemeVariant.vibrant,
      );

      expect(lightTheme.colorScheme.primary, explicitVibrant.primary);
      expect(lightTheme.colorScheme.secondary, isNot(tonalSpot.secondary));

      final headlineLarge = lightTheme.textTheme.headlineLarge!;
      expect(headlineLarge.fontWeight, FontWeight.w800);
      expect(headlineLarge.letterSpacing, closeTo(-0.5, 0.001));

      final displayLarge = lightTheme.textTheme.displayLarge!;
      expect(displayLarge.fontWeight, FontWeight.w800);
      expect(displayLarge.letterSpacing, closeTo(-0.8, 0.001));

      final menuShape = lightTheme.menuTheme.style?.shape?.resolve(
        <WidgetState>{},
      );
      expect(menuShape, isA<RoundedRectangleBorder>());
      final rounded = menuShape! as RoundedRectangleBorder;
      expect(rounded.borderRadius, BorderRadius.circular(20));

      // All standard M3E-capable button themes opt into StyleVariant.material3Expressive.
      expect(
        lightTheme.filledButtonTheme.variant,
        StyleVariant.material3Expressive,
      );
      expect(
        lightTheme.elevatedButtonTheme.variant,
        StyleVariant.material3Expressive,
      );
      expect(
        lightTheme.outlinedButtonTheme.variant,
        StyleVariant.material3Expressive,
      );
      expect(
        lightTheme.iconButtonTheme.variant,
        StyleVariant.material3Expressive,
      );

      // High-affordance dual-state Switch & tickless M3E gapped Slider.
      final selectedSwitchIcon = lightTheme.switchTheme.thumbIcon?.resolve(
        <WidgetState>{WidgetState.selected},
      );
      final unselectedSwitchIcon = lightTheme.switchTheme.thumbIcon?.resolve(
        <WidgetState>{},
      );
      expect(selectedSwitchIcon?.icon, Icons.check_rounded);
      expect(unselectedSwitchIcon?.icon, Icons.close_rounded);
      expect(
        lightTheme.sliderTheme.tickMarkShape,
        SliderTickMarkShape.noTickMark,
      );

      // Gmail / Android 16 container-on-canvas tonal hierarchy.
      final darkTheme = AppTheme.dark();
      expect(
        groupItemColor(lightTheme.colorScheme),
        lightTheme.colorScheme.surfaceContainerLowest,
      );
      expect(
        groupItemColor(darkTheme.colorScheme),
        darkTheme.colorScheme.surfaceContainerHigh,
      );
      expect(
        lightTheme.inputDecorationTheme.fillColor,
        lightTheme.colorScheme.surfaceContainer,
      );
      expect(
        darkTheme.inputDecorationTheme.fillColor,
        darkTheme.colorScheme.surfaceContainerHighest,
      );
    });

    test(
      'AppTheme.light preserves distinct 5-seed secondary and tertiary hues',
      () {
        const primarySeed = Color(0xFFD81B60);
        const neutralSeed = Color(0xFF5D646B);
        const neutralVariantSeed = Color(0xFF607D8B);

        final monochromeFiveSeed = AppTheme.light(
          palette: const SystemDynamicPalette(
            primary: primarySeed,
            secondary: primarySeed,
            tertiary: primarySeed,
            neutral: neutralSeed,
            neutralVariant: neutralVariantSeed,
          ),
        );
        final multiHueFiveSeed = AppTheme.light(
          palette: const SystemDynamicPalette(
            primary: primarySeed,
            secondary: Color(0xFF2E7D32),
            tertiary: Color(0xFFF9A825),
            neutral: neutralSeed,
            neutralVariant: neutralVariantSeed,
          ),
        );

        expect(
          multiHueFiveSeed.colorScheme.primary,
          monochromeFiveSeed.colorScheme.primary,
        );
        expect(
          multiHueFiveSeed.colorScheme.surfaceContainer,
          monochromeFiveSeed.colorScheme.surfaceContainer,
        );
        expect(
          multiHueFiveSeed.colorScheme.secondary,
          isNot(monochromeFiveSeed.colorScheme.secondary),
        );
        expect(
          multiHueFiveSeed.colorScheme.tertiary,
          isNot(monochromeFiveSeed.colorScheme.tertiary),
        );
      },
    );

    test(
      'dynamic palette keeps Tonal Spot tones and prefers Android 14+ system roles',
      () {
        const seed = Color(0xFF4285F4);
        const palette = SystemDynamicPalette(
          primary: seed,
          secondary: seed,
          tertiary: seed,
          neutral: Color(0xFF5F6368),
          neutralVariant: Color(0xFF5F6368),
        );
        final tonal = ColorScheme.fromSeed(
          seedColor: seed,
          dynamicSchemeVariant: DynamicSchemeVariant.tonalSpot,
        );
        final scheme = AppTheme.light(palette: palette).colorScheme;
        // Containers stay at the light T90 tone instead of the mid-tone seed.
        expect(scheme.primaryContainer, tonal.primaryContainer);
        expect(scheme.secondaryContainer, tonal.secondaryContainer);
        expect(scheme.surfaceContainer, tonal.surfaceContainer);
        expect(
          scheme.primaryContainer.computeLuminance(),
          greaterThan(scheme.primary.computeLuminance()),
        );

        const systemPrimary = Color(0xFF0B57D0);
        const systemSurface = Color(0xFFF0F4F9);
        const darkPrimary = Color(0xFFA8C7FA);
        const withRoles = SystemDynamicPalette(
          primary: seed,
          secondary: seed,
          tertiary: seed,
          neutral: Color(0xFF5F6368),
          neutralVariant: Color(0xFF5F6368),
          lightRoles: <String, Color>{
            'primary': systemPrimary,
            'surfaceContainer': systemSurface,
          },
          darkRoles: <String, Color>{'primary': darkPrimary},
        );
        final light = AppTheme.light(palette: withRoles).colorScheme;
        final dark = AppTheme.dark(palette: withRoles).colorScheme;
        expect(light.primary, systemPrimary);
        expect(light.surfaceContainer, systemSurface);
        expect(light.secondaryContainer, tonal.secondaryContainer);
        expect(dark.primary, darkPrimary);
      },
    );
  });

  group('Live systemPaletteChanged push & lifecycle resume refresh', () {
    testWidgets(
      'DvdaMakerApp adopts 5-seed palette, updates live on incoming systemPaletteChanged, and refreshes on resume',
      (tester) async {
        const testChannel = MethodChannel('dvda/platform_test_live_palette');
        final messenger =
            TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
        var paletteFetchCount = 0;
        var activePaletteMap = <String, int>{
          'primary': 0xFFE91E63,
          'secondary': 0xFF009688,
          'tertiary': 0xFFFF9800,
          'neutral': 0xFF607D8B,
          'neutralVariant': 0xFF78909C,
        };
        messenger.setMockMethodCallHandler(testChannel, (call) async {
          if (call.method == 'systemDynamicPalette') {
            paletteFetchCount++;
            return activePaletteMap;
          }
          if (call.method == 'appPaths') {
            return <String, String>{
              'filesDir': '/tmp/dvda_files',
              'workDir': '',
            };
          }
          return null;
        });
        addTearDown(
          () => messenger.setMockMethodCallHandler(testChannel, null),
        );

        final platform = PlatformService(channel: testChannel);
        final controller = await _createController(
          platform: platform,
          configure: (s) => s.dynamicColor = true,
        );
        addTearDown(controller.dispose);
        await controller.refreshSystemPalette();

        await tester.pumpWidget(DvdaMakerApp(controller: controller));
        await tester.pumpAndSettle();

        final initialPrimary = tester
            .widget<MaterialApp>(find.byType(MaterialApp))
            .theme!
            .colorScheme
            .primary;
        final expectedInitial = AppTheme.light(
          palette: SystemDynamicPalette.fromMap(activePaletteMap),
        ).colorScheme.primary;
        expect(initialPrimary, expectedInitial);

        final pushedPaletteMap = <String, int>{
          'primary': 0xFF2E7D32,
          'secondary': 0xFF1565C0,
          'tertiary': 0xFFD84315,
          'neutral': 0xFF5D4037,
          'neutralVariant': 0xFF6D4C41,
        };
        final encoded = const StandardMethodCodec().encodeMethodCall(
          MethodCall('systemPaletteChanged', pushedPaletteMap),
        );
        await messenger.handlePlatformMessage(
          testChannel.name,
          encoded,
          (_) {},
        );
        await tester.pumpAndSettle();

        final pushedPrimary = tester
            .widget<MaterialApp>(find.byType(MaterialApp))
            .theme!
            .colorScheme
            .primary;
        final expectedPushed = AppTheme.light(
          palette: SystemDynamicPalette.fromMap(pushedPaletteMap),
        ).colorScheme.primary;
        expect(pushedPrimary, expectedPushed);
        expect(pushedPrimary, isNot(initialPrimary));

        final countBeforeResume = paletteFetchCount;
        activePaletteMap = <String, int>{
          'primary': 0xFF6A1B9A,
          'secondary': 0xFF00838F,
          'tertiary': 0xFFC62828,
          'neutral': 0xFF455A64,
          'neutralVariant': 0xFF546E7A,
        };
        tester.binding.handleAppLifecycleStateChanged(
          AppLifecycleState.resumed,
        );
        await tester.pumpAndSettle();

        expect(paletteFetchCount, greaterThan(countBeforeResume));
        final resumedPrimary = tester
            .widget<MaterialApp>(find.byType(MaterialApp))
            .theme!
            .colorScheme
            .primary;
        expect(
          resumedPrimary,
          AppTheme.light(
            palette: SystemDynamicPalette.fromMap(activePaletteMap),
          ).colorScheme.primary,
        );
      },
    );
  });

  group('ExpressiveNavigationRail (collapsed & extended)', () {
    testWidgets(
      'uses collapsed ExpressiveNavigationRail at 800x700 and switches tabs cleanly',
      (tester) async {
        tester.view.physicalSize = const Size(800, 700);
        tester.view.devicePixelRatio = 1;
        addTearDown(tester.view.resetPhysicalSize);
        addTearDown(tester.view.resetDevicePixelRatio);

        final controller = await _createController();
        addTearDown(controller.dispose);
        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: HomeScreen(controller: controller),
          ),
        );
        await tester.pumpAndSettle();

        expect(find.byType(ExpressiveNavigationRail), findsOneWidget);
        expect(find.byType(ExpressiveNavigationBar), findsNothing);
        expect(
          tester
              .widget<ExpressiveNavigationRail>(
                find.byType(ExpressiveNavigationRail),
              )
              .extended,
          isFalse,
        );

        await tester.tap(
          find.descendant(
            of: find.byType(ExpressiveNavigationRail),
            matching: find.text(controller.strings.tabTask),
          ),
        );
        await tester.pumpAndSettle();
        expect(find.byType(TaskSection), findsOneWidget);
      },
    );

    testWidgets(
      'uses extended ExpressiveNavigationRail at 1280x800 and disables non-task tabs while running',
      (tester) async {
        tester.view.physicalSize = const Size(1280, 800);
        tester.view.devicePixelRatio = 1;
        addTearDown(tester.view.resetPhysicalSize);
        addTearDown(tester.view.resetDevicePixelRatio);

        final destinations = <ExpressiveDestination>[
          const ExpressiveDestination(
            icon: Icons.album_outlined,
            selectedIcon: Icons.album,
            label: 'Setup',
            enabled: false,
          ),
          const ExpressiveDestination(
            icon: Icons.play_circle_outline_rounded,
            selectedIcon: Icons.play_circle,
            label: 'Task',
            enabled: true,
            decorate: _testBadgeDecorator,
          ),
        ];
        var selected = 1;
        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: Scaffold(
              body: Row(
                children: <Widget>[
                  ExpressiveNavigationRail(
                    selectedIndex: selected,
                    extended: true,
                    destinations: destinations,
                    onSelected: (index) => selected = index,
                  ),
                ],
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();

        final rail = tester.widget<ExpressiveNavigationRail>(
          find.byType(ExpressiveNavigationRail),
        );
        expect(rail.extended, isTrue);
        expect(find.byType(Badge), findsOneWidget);
        await tester.tap(find.text('Setup'), warnIfMissed: false);
        await tester.pump();
        expect(selected, 1);
      },
    );

    testWidgets(
      'Split ExpressiveFab stays 64px tall at bottom-end on narrow screens',
      (tester) async {
        tester.view.devicePixelRatio = 1.0;
        tester.view.physicalSize = const Size(360, 800);
        addTearDown(() {
          tester.view.resetPhysicalSize();
          tester.view.resetDevicePixelRatio();
        });

        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.dark(),
            home: Scaffold(
              body: const SizedBox.expand(),
              floatingActionButton: ExpressiveFab(
                icon: const Icon(Icons.play_arrow_rounded),
                label: '继续制作',
                onPressed: () {},
                splitMenuItems: <ExpressiveSplitMenuItem>[
                  ExpressiveSplitMenuItem(
                    icon: Icons.replay_rounded,
                    label: '重新制作',
                    onSelected: () {},
                  ),
                ],
              ),
              bottomNavigationBar: const SizedBox(height: 80),
            ),
          ),
        );
        await tester.pumpAndSettle();

        final fabRect = tester.getRect(find.byType(ExpressiveFab));
        final menuRect = tester.getRect(find.byType(MenuAnchor));
        expect(fabRect.height, closeTo(64.0, 1.0));
        expect(menuRect.height, closeTo(64.0, 1.0));
        expect(menuRect.width, closeTo(48.0, 1.0));
        expect(fabRect.top, greaterThan(500.0));
      },
    );

    testWidgets(
      'ExpressiveNavigationBar docks full-width at 64dp with zero elevation and chromatic active label',
      (tester) async {
        tester.view.devicePixelRatio = 1.0;
        tester.view.physicalSize = const Size(393, 800);
        addTearDown(() {
          tester.view.resetPhysicalSize();
          tester.view.resetDevicePixelRatio();
        });

        final theme = AppTheme.light();
        final scheme = theme.colorScheme;
        await tester.pumpWidget(
          MaterialApp(
            theme: theme,
            home: Scaffold(
              body: const SizedBox.expand(),
              bottomNavigationBar: ExpressiveNavigationBar(
                selectedIndex: 0,
                onSelected: (_) {},
                destinations: const <ExpressiveDestination>[
                  ExpressiveDestination(
                    icon: Icons.album_outlined,
                    selectedIcon: Icons.album,
                    label: 'Setup',
                  ),
                  ExpressiveDestination(
                    icon: Icons.graphic_eq_rounded,
                    selectedIcon: Icons.graphic_eq_rounded,
                    label: 'Audio',
                  ),
                ],
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();

        final barFinder = find.byType(ExpressiveNavigationBar);
        final barRect = tester.getRect(barFinder);
        expect(barRect.left, 0);
        expect(barRect.width, 393);
        expect(barRect.height, closeTo(64.0, 1.0));

        final barMaterial = tester.widget<Material>(
          find.descendant(of: barFinder, matching: find.byType(Material)).first,
        );
        expect(barMaterial.elevation, 0);
        expect(barMaterial.color, scheme.surfaceContainerHigh);

        final activeLabel = tester.widget<Text>(find.text('Setup'));
        expect(activeLabel.style?.color, scheme.onSecondaryContainer);
        expect(activeLabel.style?.fontWeight, FontWeight.w700);
      },
    );
  });

  group('ConnectedButtonGroup log filter & LogViewerPage floating toolbar', () {
    testWidgets(
      'TaskSection renders ConnectedButtonGroup<bool> without SegmentedButton and filters logs',
      (tester) async {
        final messenger =
            TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
        messenger.setMockMethodCallHandler(SystemChannels.platform, (
          call,
        ) async {
          return null;
        });
        addTearDown(
          () =>
              messenger.setMockMethodCallHandler(SystemChannels.platform, null),
        );

        final controller = await _createController(
          configure: (s) {
            s.source = '/sdcard/Music';
            s.sourceStagingPath = _stubSourceMirror;
            s.sourceTreeUri = 'content://tree/src';
            s.sourceMirrorDirty = false;
            s.finalDir = '/sdcard/Out';
            s.finalTreeUri = 'content://tree/out';
          },
          bridgeRunProfile: (_, _) async => jsonEncode(<String, Object>{
            'Ok': false,
            'Message': 'encode failed',
            'Log': 'Scanning tracks\nERROR: corrupt frame header',
            'ProgressDone': 50,
            'ProgressTotal': 100,
          }),
          logFormatter: (_, raw) => FormattedLogView(
            text: raw,
            problemText: 'ERROR: corrupt frame header',
            problems: 1,
          ),
        );
        addTearDown(controller.dispose);
        await controller.runAction('build');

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

        expect(find.byKey(const ValueKey('log-filter-group')), findsOneWidget);
        expect(find.byType(SegmentedButton<bool>), findsNothing);
        expect(find.textContaining('Scanning tracks'), findsOneWidget);
        expect(
          find.textContaining('ERROR: corrupt frame header'),
          findsOneWidget,
        );

        await tester.tap(find.text(controller.strings.onlyIssues));
        await tester.pumpAndSettle();
        expect(find.textContaining('Scanning tracks'), findsNothing);
        expect(
          find.textContaining('ERROR: corrupt frame header'),
          findsOneWidget,
        );

        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: LogViewerPage(controller: controller),
          ),
        );
        await tester.pumpAndSettle();

        expect(find.byType(ExpressiveFloatingToolbar), findsOneWidget);
        expect(
          tester.getSize(find.byType(ExpressiveFloatingToolbar)).height,
          closeTo(64.0, 1.0),
        );
        expect(find.byTooltip(controller.strings.copyLog), findsOneWidget);
        expect(find.byTooltip(controller.strings.exportLog), findsOneWidget);
        expect(find.textContaining('Scanning tracks'), findsOneWidget);

        final filterButton = find.descendant(
          of: find.byType(ExpressiveFloatingToolbar),
          matching: find.byWidgetPredicate(
            (w) =>
                w is Tooltip &&
                (w.message == controller.strings.onlyIssues ||
                    w.message == controller.strings.logAll),
          ),
        );
        expect(filterButton, findsOneWidget);
        await tester.tap(filterButton);
        await tester.pumpAndSettle();
        expect(find.textContaining('Scanning tracks'), findsNothing);
        expect(
          find.textContaining('ERROR: corrupt frame header'),
          findsOneWidget,
        );

        // ConnectedButtonGroup uses M3E filled toggle roles (primary checked).
        final lightScheme = AppTheme.light().colorScheme;
        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: Scaffold(
              body: Center(
                child: ConnectedButtonGroup<String>(
                  values: const <String>['a', 'b'],
                  labels: const <String>['Alpha', 'Beta'],
                  selected: 'a',
                  onSelected: (_) {},
                ),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();
        final selectedSegMaterial = tester.widget<Material>(
          find
              .ancestor(of: find.text('Alpha'), matching: find.byType(Material))
              .first,
        );
        final unselectedSegMaterial = tester.widget<Material>(
          find
              .ancestor(of: find.text('Beta'), matching: find.byType(Material))
              .first,
        );
        expect(selectedSegMaterial.color, lightScheme.primary);
        expect(unselectedSegMaterial.color, lightScheme.surfaceContainer);
      },
    );
  });

  group('Resumable unfinished progress Split FAB & Split Hero button', () {
    testWidgets(
      'ExpressiveFab preserves strictly 1 Opacity descendant in normal & split modes and triggers build_restart',
      (tester) async {
        tester.view.physicalSize = const Size(393, 850);
        tester.view.devicePixelRatio = 1;
        addTearDown(tester.view.resetPhysicalSize);
        addTearDown(tester.view.resetDevicePixelRatio);

        final actions = <String>[];
        final controller = await _createController(
          configure: (s) {
            s.source = '/sdcard/Music';
            s.sourceStagingPath = _stubSourceMirror;
            s.sourceTreeUri = 'content://tree/src';
            s.sourceMirrorDirty = false;
            s.finalDir = '/sdcard/Out';
            s.finalTreeUri = 'content://tree/out';
          },
          bridgeRunProfile: (_, action) async {
            actions.add(action);
            if (action == 'status') {
              return jsonEncode(<String, Object>{
                'Ok': true,
                'Message': jsonEncode(<String, Object>{
                  'Ok': true,
                  'Unfinished': false,
                }),
                'Log': '',
              });
            }
            return jsonEncode(<String, Object>{
              'Ok': true,
              'Message': 'done',
              'Log': '',
              'ProgressDone': 100,
              'ProgressTotal': 100,
            });
          },
        );
        addTearDown(controller.dispose);

        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: HomeScreen(controller: controller),
          ),
        );
        await tester.pumpAndSettle();

        expect(
          find.descendant(
            of: find.byType(ExpressiveFab),
            matching: find.byType(Opacity),
          ),
          findsOneWidget,
        );
        expect(find.text(controller.strings.actionBuild), findsOneWidget);

        controller.setUnfinishedProgress(true);
        await tester.pumpAndSettle();

        expect(
          find.descendant(
            of: find.byType(ExpressiveFab),
            matching: find.byType(Opacity),
          ),
          findsOneWidget,
        );
        expect(find.text(controller.strings.buildContinue), findsOneWidget);

        await tester.tap(
          find.descendant(
            of: find.byType(ExpressiveFab),
            matching: find.byIcon(Icons.keyboard_arrow_down_rounded),
          ),
        );
        await tester.pumpAndSettle();

        expect(find.text(controller.strings.buildRestart), findsOneWidget);
        expect(find.text(controller.strings.discardAndCleanup), findsOneWidget);

        await tester.tap(find.text(controller.strings.buildRestart));
        await tester.pumpAndSettle();
        expect(actions, contains('build_restart'));
      },
    );

    testWidgets(
      'TaskSection shows ExpressiveSplitButton when hasUnfinishedProgress is true and fires callbacks',
      (tester) async {
        final controller = await _createController();
        addTearDown(controller.dispose);
        controller.setUnfinishedProgress(true);

        var resumed = false;
        var restarted = false;

        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: Scaffold(
              body: SingleChildScrollView(
                child: TaskSection(
                  controller: controller,
                  onResumeBuild: () => resumed = true,
                  onRestartBuild: () => restarted = true,
                ),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();

        final splitFinder = find.byKey(const ValueKey('task-resume-split'));
        expect(splitFinder, findsOneWidget);
        expect(find.byType(ExpressiveSplitButton), findsOneWidget);

        await tester.tap(
          find.descendant(
            of: splitFinder,
            matching: find.text(controller.strings.buildContinue),
          ),
        );
        await tester.pumpAndSettle();
        expect(resumed, isTrue);

        await tester.tap(
          find.descendant(
            of: splitFinder,
            matching: find.byIcon(Icons.keyboard_arrow_down_rounded),
          ),
        );
        await tester.pumpAndSettle();
        await tester.tap(find.text(controller.strings.buildRestart));
        await tester.pumpAndSettle();
        expect(restarted, isTrue);
      },
    );
  });

  group('Unified PageHeader & adaptive two-pane layouts', () {
    testWidgets(
      'SettingsPage and AuthorCreditsPage render unified PageHeader with BackButton',
      (tester) async {
        final controller = await _createController();
        addTearDown(controller.dispose);

        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: HomeScreen(controller: controller),
          ),
        );
        await tester.pumpAndSettle();

        await tester.tap(find.byTooltip(controller.strings.settings));
        await tester.pumpAndSettle();

        expect(find.byType(SettingsPage), findsOneWidget);
        final settingsHeader = find.descendant(
          of: find.byType(SettingsPage),
          matching: find.byType(PageHeader),
        );
        expect(settingsHeader, findsOneWidget);
        expect(
          find.descendant(
            of: settingsHeader,
            matching: find.byType(BackButton),
          ),
          findsOneWidget,
        );

        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: const Scaffold(body: SizedBox.shrink()),
          ),
        );
        await tester.pumpAndSettle();
        tester
            .state<NavigatorState>(find.byType(Navigator))
            .push(
              MaterialPageRoute<void>(
                builder: (_) => AuthorCreditsPage(strings: controller.strings),
              ),
            );
        await tester.pumpAndSettle();

        expect(find.byType(AuthorCreditsPage), findsOneWidget);
        expect(find.byType(PageHeader), findsOneWidget);
        expect(
          find.descendant(
            of: find.byType(PageHeader),
            matching: find.byType(BackButton),
          ),
          findsOneWidget,
        );

        // Scrolling down shifts PageHeader background smoothly from
        // surfaceContainer toward surfaceContainerHigh.
        final scheme = AppTheme.light().colorScheme;
        Material headerMaterial() => tester.widget<Material>(
          find
              .descendant(
                of: find.byType(PageHeader),
                matching: find.byType(Material),
              )
              .first,
        );
        expect(headerMaterial().color, scheme.surfaceContainer);
        await tester.drag(find.byType(CustomScrollView), const Offset(0, -180));
        await tester.pumpAndSettle();
        expect(headerMaterial().color, scheme.surfaceContainerHigh);
      },
    );

    testWidgets(
      'BasicsSection and AuthorCreditsPage stack at 400x850 and render side-by-side two-pane at 1100x850 without overflow',
      (tester) async {
        final controller = await _createController();
        addTearDown(controller.dispose);

        tester.view.physicalSize = const Size(400, 850);
        tester.view.devicePixelRatio = 1;
        addTearDown(tester.view.resetPhysicalSize);
        addTearDown(tester.view.resetDevicePixelRatio);

        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: Scaffold(
              body: SingleChildScrollView(
                child: BasicsSection(controller: controller),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();
        expect(tester.takeException(), isNull);
        final narrowReadiness = tester.getRect(find.byType(ReadinessCard));
        final narrowSource = tester.getRect(
          find.byKey(const ValueKey('source-folder')),
        );
        expect(narrowReadiness.bottom, lessThanOrEqualTo(narrowSource.top));

        tester.view.physicalSize = const Size(1100, 850);
        await tester.pumpAndSettle();
        expect(tester.takeException(), isNull);
        final wideReadiness = tester.getRect(find.byType(ReadinessCard));
        final wideSource = tester.getRect(
          find.byKey(const ValueKey('source-folder')),
        );
        expect(wideReadiness.right, lessThan(wideSource.left));

        tester.view.physicalSize = const Size(400, 850);
        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: AuthorCreditsPage(strings: controller.strings),
          ),
        );
        await tester.pumpAndSettle();
        expect(tester.takeException(), isNull);
        final narrowFirstGroup = tester.getRect(
          find.byType(SettingsGroup).first,
        );
        final narrowLastGroup = tester.getRect(find.byType(SettingsGroup).last);
        expect(narrowFirstGroup.bottom, lessThanOrEqualTo(narrowLastGroup.top));

        tester.view.physicalSize = const Size(1100, 850);
        await tester.pumpAndSettle();
        expect(tester.takeException(), isNull);
        final wideFirstGroup = tester.getRect(find.byType(SettingsGroup).first);
        final wideLastGroup = tester.getRect(find.byType(SettingsGroup).last);
        expect(wideFirstGroup.right, lessThan(wideLastGroup.left));
      },
    );
  });

  group('AndroidManifest & DESIGN.md formal validation', () {
    test('AndroidManifest enables predictive back and DESIGN.md satisfies Stitch spec & code parity', () {
      final dirs = _resolveDirectories();
      final manifestFile = File(
        '${dirs.androidDir.path}/android/app/src/main/AndroidManifest.xml',
      );
      expect(manifestFile.existsSync(), isTrue);
      final manifest = manifestFile.readAsStringSync();
      expect(manifest, contains('android:enableOnBackInvokedCallback="true"'));

      final designFile = File('${dirs.repoRoot.path}/DESIGN.md');
      expect(designFile.existsSync(), isTrue);
      final rawDesign = designFile.readAsStringSync().replaceAll('\r\n', '\n');
      expect(rawDesign.startsWith('---\n'), isTrue);

      final closeIndex = rawDesign.indexOf('\n---\n', 4);
      expect(closeIndex, greaterThan(4));

      final yamlText = rawDesign.substring(4, closeIndex);
      final yamlLines = yamlText.split('\n');
      final body = rawDesign.substring(closeIndex + 5);

      const allowedTopKeys = <String>{
        'version',
        'name',
        'description',
        'omitted',
        'colors',
        'typography',
        'rounded',
        'spacing',
        'motion',
        'components',
      };
      final seenTopKeys = <String>{};
      for (final line in yamlLines) {
        if (line.trim().isEmpty || line.trim().startsWith('#')) {
          continue;
        }
        if (!line.startsWith(' ') && !line.startsWith('\t')) {
          final idx = line.indexOf(':');
          expect(idx, greaterThan(0));
          final key = line.substring(0, idx).trim();
          expect(
            allowedTopKeys,
            contains(key),
            reason: 'Unexpected YAML top-level key: $key',
          );
          expect(
            seenTopKeys.add(key),
            isTrue,
            reason: 'Duplicate YAML top-level key: $key',
          );
        }
      }

      final parsedYaml = _parseYamlMap(yamlLines);

      final tokenRefRegex = RegExp(r'\{([a-zA-Z0-9_.-]+)\}');
      for (final match in tokenRefRegex.allMatches(yamlText)) {
        final path = match.group(1)!;
        expect(
          _lookupYamlPath(parsedYaml, path),
          isNotNull,
          reason: 'Unresolved DESIGN.md token reference: {$path}',
        );
      }

      final flattenedCssVars = <String>{};
      void checkCollisions(Map<String, Object?> map, String prefix) {
        for (final entry in map.entries) {
          final joined = prefix.isEmpty ? entry.key : '$prefix-${entry.key}';
          final val = entry.value;
          if (val is Map<String, Object?>) {
            checkCollisions(val, joined);
          } else {
            expect(
              flattenedCssVars.add(joined),
              isTrue,
              reason: 'CSS property collision on: $joined',
            );
          }
        }
      }

      checkCollisions(parsedYaml, '');

      final expectedSections = <String>[
        'Overview',
        'Colors',
        'Typography',
        'Layout',
        'Elevation & Depth',
        'Shapes',
        'Motion & Micro-interaction',
        'Voice & Content Strategy',
        'Components',
        "Do's and Don'ts",
      ];
      final foundSections = <String>[];
      var inFence = false;
      for (final line in body.split('\n')) {
        if (line.trimLeft().startsWith('```')) {
          if (!inFence) {
            expect(
              line.trim().toLowerCase(),
              isNot('```yaml'),
              reason: 'Body must not declare extra YAML token blocks',
            );
          }
          inFence = !inFence;
          continue;
        }
        if (!inFence && line.startsWith('## ')) {
          foundSections.add(line.substring(3).trim());
        }
      }
      expect(foundSections, expectedSections);

      final fileRefRegex = RegExp(r'`@([^`]+)`');
      final refs = fileRefRegex.allMatches(body).toList();
      expect(refs, isNotEmpty);
      for (final match in refs) {
        final rawRef = match.group(1)!;
        expect(
          rawRef.startsWith('/'),
          isFalse,
          reason: '@ref must not have leading slash: $rawRef',
        );
        final pathOnly = rawRef.split('#').first;
        expect(
          File('${dirs.repoRoot.path}/$pathOnly').existsSync(),
          isTrue,
          reason: 'Missing @ref file in repository: $pathOnly',
        );
      }

      expect(
        _lookupYamlPath(parsedYaml, 'colors.brand-seed'),
        _hexRgb(AppTheme.brandSeed),
      );
      final lightScheme = AppTheme.light().colorScheme;
      final darkScheme = AppTheme.dark().colorScheme;
      final lightChecks = <String, Color>{
        'primary': lightScheme.primary,
        'on-primary': lightScheme.onPrimary,
        'primary-container': lightScheme.primaryContainer,
        'secondary': lightScheme.secondary,
        'tertiary': lightScheme.tertiary,
        'surface-container': lightScheme.surfaceContainer,
        'surface-bright': lightScheme.surfaceBright,
      };
      for (final e in lightChecks.entries) {
        expect(
          _lookupYamlPath(parsedYaml, 'colors.light.${e.key}'),
          _hexRgb(e.value),
          reason: 'Light color mismatch for ${e.key}',
        );
      }
      final darkChecks = <String, Color>{
        'primary': darkScheme.primary,
        'on-primary': darkScheme.onPrimary,
        'primary-container': darkScheme.primaryContainer,
        'secondary': darkScheme.secondary,
        'tertiary': darkScheme.tertiary,
        'surface-container': darkScheme.surfaceContainer,
        'surface-bright': darkScheme.surfaceBright,
      };
      for (final e in darkChecks.entries) {
        expect(
          _lookupYamlPath(parsedYaml, 'colors.dark.${e.key}'),
          _hexRgb(e.value),
          reason: 'Dark color mismatch for ${e.key}',
        );
      }
    });
  });

  group('Google 4-color gradient app logo & adaptive launcher resources', () {
    testWidgets(
      'ExpressiveAppLogo renders in AuthorCreditsPage, bounces on tap, and keeps unified Google 4-color white-background branding across themes',
      (tester) async {
        final controller = await _createController();
        addTearDown(controller.dispose);

        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(),
            home: AuthorCreditsPage(strings: controller.strings),
          ),
        );
        await tester.pumpAndSettle();

        final logoFinder = find.byType(ExpressiveAppLogo);
        expect(logoFinder, findsOneWidget);

        final customPaintFinder = find.descendant(
          of: logoFinder,
          matching: find.byType(CustomPaint),
        );
        final lightPainter =
            tester.widget<CustomPaint>(customPaintFinder).painter!
                as ExpressiveAppLogoPainter;
        expect(lightPainter.palette.background, const Color(0xFFFFFFFF));
        expect(lightPainter.palette.discRed, const Color(0xFFEA4335));
        expect(lightPainter.palette.discYellow, const Color(0xFFFBBC05));
        expect(lightPainter.palette.discGreen, const Color(0xFF34A853));
        expect(lightPainter.palette.badgeMid, const Color(0xFF4285F4));
        expect(lightPainter.palette.bars, const Color(0xFFFFFFFF));

        await tester.tap(logoFinder);
        await tester.pump();
        await tester.pumpAndSettle();
        expect(tester.takeException(), isNull);

        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.dark(),
            home: AuthorCreditsPage(strings: controller.strings),
          ),
        );
        await tester.pumpAndSettle();
        final darkPainter =
            tester.widget<CustomPaint>(customPaintFinder).painter!
                as ExpressiveAppLogoPainter;
        expect(darkPainter.palette.background, const Color(0xFFFFFFFF));
        expect(darkPainter.palette.discRed, lightPainter.palette.discRed);
        expect(darkPainter.palette.discYellow, lightPainter.palette.discYellow);
        expect(darkPainter.palette.discGreen, lightPainter.palette.discGreen);
        expect(darkPainter.palette.badgeMid, lightPainter.palette.badgeMid);
        expect(darkPainter.palette.border, isNot(lightPainter.palette.border));

        const greenPalette = SystemDynamicPalette(
          primary: Color(0xFF2E7D32),
          secondary: Color(0xFF00796B),
          tertiary: Color(0xFFE65100),
          neutral: Color(0xFF546E7A),
          neutralVariant: Color(0xFF607D8B),
        );
        await tester.pumpWidget(
          MaterialApp(
            theme: AppTheme.light(palette: greenPalette),
            home: AuthorCreditsPage(strings: controller.strings),
          ),
        );
        await tester.pumpAndSettle();
        final dynamicPainter =
            tester.widget<CustomPaint>(customPaintFinder).painter!
                as ExpressiveAppLogoPainter;
        expect(dynamicPainter.palette.background, const Color(0xFFFFFFFF));
        expect(dynamicPainter.palette.discRed, const Color(0xFFEA4335));
        expect(dynamicPainter.palette.badgeMid, const Color(0xFF4285F4));
      },
    );

    test(
      'Adaptive launcher XML uses Google 4-color gradient on pure white background with monochrome themed layer',
      () {
        final dirs = _resolveDirectories();
        final resDir = Directory(
          '${dirs.androidDir.path}/android/app/src/main/res',
        );

        final adaptiveXml = File(
          '${resDir.path}/mipmap-anydpi-v26/ic_launcher.xml',
        ).readAsStringSync();
        expect(adaptiveXml, contains('<adaptive-icon'));
        expect(adaptiveXml, contains('@drawable/ic_launcher_background'));
        expect(adaptiveXml, contains('@drawable/ic_launcher_foreground'));
        expect(adaptiveXml, contains('<monochrome'));
        expect(adaptiveXml, contains('@drawable/ic_launcher_monochrome'));

        final bgXml = File('${resDir.path}/drawable/ic_launcher_background.xml')
            .readAsStringSync();
        expect(bgXml, contains('@color/ic_logo_bg'));
        expect(bgXml, isNot(contains('ic_logo_bg_halo')));

        final fgXml = File('${resDir.path}/drawable/ic_launcher_foreground.xml')
            .readAsStringSync();
        expect(fgXml, contains('@color/ic_logo_disc_red'));
        expect(fgXml, contains('@color/ic_logo_disc_yellow'));
        expect(fgXml, contains('@color/ic_logo_disc_green'));
        expect(fgXml, contains('@color/ic_logo_disc_teal'));
        expect(fgXml, contains('@color/ic_logo_ambient_light'));
        expect(fgXml, contains('@color/ic_logo_sheen_peak'));
        expect(fgXml, contains('@color/ic_logo_sheen_mid'));
        expect(fgXml, contains('@color/ic_logo_sheen_base'));
        expect(fgXml, contains('@color/ic_logo_sheen_low'));
        expect(fgXml, contains('@color/ic_logo_track_ring'));
        expect(fgXml, contains('@color/ic_logo_hub_start'));
        expect(fgXml, contains('android:type="linear"'));
        expect(fgXml, contains('android:type="sweep"'));
        expect(fgXml, contains('@color/ic_logo_badge_start'));
        expect(fgXml, contains('@color/ic_logo_badge_mid'));
        expect(fgXml, contains('@color/ic_logo_badge_end'));
        expect(fgXml, contains('@color/ic_logo_bars'));
        expect(fgXml, isNot(contains('stroke')));

        final monoXml = File(
          '${resDir.path}/drawable/ic_launcher_monochrome.xml',
        ).readAsStringSync();
        expect(monoXml, contains('#FFFFFFFF'));
        expect(monoXml, contains('android:fillType="evenOdd"'));
        expect(monoXml, isNot(contains('stroke')));

        for (final folder in <String>[
          'values',
          'values-night',
          'values-v31',
          'values-night-v31',
        ]) {
          final colorsXml = File('${resDir.path}/$folder/colors.xml')
              .readAsStringSync();
          expect(colorsXml, contains('<color name="ic_logo_bg">#FFFFFF</color>'));
        }
        final baseColors = File('${resDir.path}/values/colors.xml')
            .readAsStringSync();
        expect(baseColors, contains('#EA4335'));
        expect(baseColors, contains('#FBBC05'));
        expect(baseColors, contains('#34A853'));
        expect(baseColors, contains('#4285F4'));
        for (final v31Folder in <String>['values-v31', 'values-night-v31']) {
          final v31Colors = File('${resDir.path}/$v31Folder/colors.xml')
              .readAsStringSync();
          expect(v31Colors, contains('@android:color/system_neutral1_'));
          expect(
            File('${resDir.path}/$v31Folder/styles.xml').readAsStringSync(),
            contains('windowSplashScreenBackground'),
          );
        }
      },
    );
  });
}

Widget _testBadgeDecorator(Widget icon) => Badge(smallSize: 8, child: icon);
