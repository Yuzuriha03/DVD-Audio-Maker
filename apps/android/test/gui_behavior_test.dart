import 'dart:convert';

import 'package:dvda_maker/bridge.dart';
import 'package:dvda_maker/src/localization/app_strings.dart';
import 'package:dvda_maker/src/models/app_settings.dart';
import 'package:dvda_maker/src/services/app_controller.dart';
import 'package:dvda_maker/src/services/platform_service.dart';
import 'package:dvda_maker/src/services/settings_store.dart';
import 'package:dvda_maker/src/ui/author_credits_page.dart';
import 'package:dvda_maker/src/ui/home_screen.dart';
import 'package:dvda_maker/src/ui/sections/basics_section.dart';
import 'package:dvda_maker/src/ui/sections/audio_section.dart';
import 'package:dvda_maker/src/ui/sections/menu_section.dart';
import 'package:dvda_maker/src/ui/sections/task_section.dart';
import 'package:dvda_maker/src/ui/widgets/expressive.dart';
import 'package:dvda_maker/src/ui/widgets/expressive_navigation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:dvda_maker/src/models/profile_catalog.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'profile_catalog_fixture.dart';

Future<AppController> _controller({
  TaskBridgeRunner? bridgeRunProfile,
  ProfileIssueValidator? bridgeValidateProfile,
  ProfileIssueText? bridgeIssueMessage,
}) async {
  SharedPreferences.setMockInitialValues(<String, Object>{});
  return AppController(
    settings: AppSettings(),
    store: await SettingsStore.open(),
    platform: PlatformService(),
    bridgeRunProfile: bridgeRunProfile,
    bridgeValidateProfile: bridgeValidateProfile,
    bridgeIssueMessage: bridgeIssueMessage,
  );
}

/// Shared-validation/bridge double: widget tests must not need a live Rust
/// library, and SAF tests exercise only the platform adapter flow.
Future<String> _bridgeOk(String profileJson, String action) async {
  return jsonEncode(<String, Object>{
    'Ok': true,
    'Message': 'done',
    'Log': '',
    'ProgressDone': 100,
    'ProgressTotal': 100,
  });
}

List<ProfileIssueView> _noIssues(String valuesJson, bool forTask) {
  return const <ProfileIssueView>[];
}

class FakeRunningController extends AppController {
  FakeRunningController({
    required super.settings,
    required super.store,
    required super.platform,
  });

  bool running = false;
  bool stopRequested = false;
  String fakeProgressText = '';
  int? fakePercent;

  @override
  String get progressText => fakeProgressText;

  @override
  int? get progressPercent => fakePercent;

  @override
  bool get isRunning => running;

  @override
  bool get cancelRequested => stopRequested;

  @override
  Future<bool> checkUnfinished() async => false;

  @override
  Future<TaskOutcome?> runAction(String action) async {
    running = true;
    notifyListeners();
    return null;
  }

  @override
  void cancel() {
    stopRequested = true;
    notifyListeners();
  }

  @override
  Future<void> cancelAndWait() async {
    stopRequested = true;
    running = false;
    notifyListeners();
  }
}

void main() {
  setUpAll(() => ProfileCatalog.install(testCatalog()));
  setUp(AppBridge.resetInitializationForTests);

  TestWidgetsFlutterBinding.ensureInitialized();

  testWidgets(
    'audio options follow Windows visibility and external import rules',
    (tester) async {
      final controller = await _controller();
      addTearDown(controller.dispose);
      await tester.pumpWidget(
        MaterialApp(
          home: AnimatedBuilder(
            animation: controller,
            builder: (context, _) => Scaffold(
              body: SingleChildScrollView(
                child: AudioSection(controller: controller),
              ),
            ),
          ),
        ),
      );
      final strings = controller.strings;

      expect(find.text(strings.dither16), findsNothing);
      final bits = find.byKey(const ValueKey('bits-group'));
      await tester.ensureVisible(bits);
      await tester.tap(
        find.descendant(of: bits, matching: find.text('16 bit')),
      );
      await tester.pumpAndSettle();
      expect(find.text(strings.dither16), findsOneWidget);

      final external = find.byKey(const ValueKey('mode-external'));
      await tester.ensureVisible(external);
      await tester.tap(external);
      await tester.pumpAndSettle();

      ConnectedButtonGroup<String> group(String key) => tester
          .widget<ConnectedButtonGroup<String>>(find.byKey(ValueKey(key)));
      expect(group('sample-rate-group').onSelected, isNull);
      expect(group('bits-group').onSelected, isNull);
      expect(find.text(strings.externalDir), findsOneWidget);
      expect(find.text(strings.dither16), findsNothing);
    },
  );

  testWidgets(
    'LPCM hides the invalid 20-bit option but preserves an external 20-bit value',
    (tester) async {
      final controller = await _controller();
      addTearDown(controller.dispose);
      // An imported profile may carry 20-bit LPCM; it must not be rewritten.
      controller.settings.bits = '20';
      await tester.pumpWidget(
        MaterialApp(
          home: AnimatedBuilder(
            animation: controller,
            builder: (context, _) => Scaffold(
              body: SingleChildScrollView(
                child: AudioSection(controller: controller),
              ),
            ),
          ),
        ),
      );

      await tester.tap(find.byKey(const ValueKey('mode-lpcm')));
      await tester.pumpAndSettle();
      expect(controller.settings.audioMode, 'lpcm');
      // No silent 20 -> 24 rewrite: the shared Rust invalid_bits rule rejects
      // this combination when a task starts (core/bridge tests cover it).
      expect(controller.settings.bits, '20');

      final bits = find.byKey(const ValueKey('bits-group'));
      Finder option(String label) =>
          find.descendant(of: bits, matching: find.text(label));
      expect(option('20 bit'), findsNothing);
      expect(option('16 bit'), findsOneWidget);
      expect(option('24 bit'), findsOneWidget);
    },
  );

  testWidgets('LPCM and MLP transitions animate bit-depth options smoothly', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(500, 900);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    final controller = await _controller();
    addTearDown(controller.dispose);
    await tester.pumpWidget(
      MaterialApp(
        home: AnimatedBuilder(
          animation: controller,
          builder: (context, _) => Scaffold(
            body: SingleChildScrollView(
              child: AudioSection(controller: controller),
            ),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    final bits = find.byKey(const ValueKey('bits-group'));
    final seg16 = find.descendant(
      of: bits,
      matching: find.byKey(const ValueKey<String>('16')),
    );
    final seg20 = find.descendant(
      of: bits,
      matching: find.byKey(const ValueKey<String>('20')),
    );
    final seg24 = find.descendant(
      of: bits,
      matching: find.byKey(const ValueKey<String>('24')),
    );

    final start16 = tester.getRect(seg16).width;
    final start20 = tester.getRect(seg20).width;

    await tester.tap(find.byKey(const ValueKey('mode-lpcm')));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 80));

    expect(tester.takeException(), isNull);
    final clip20Out = find
        .ancestor(of: seg20, matching: find.byType(ClipRect))
        .first;
    final mid20OutWidth = tester.getRect(clip20Out).width;
    expect(mid20OutWidth, greaterThan(0));
    expect(mid20OutWidth, lessThan(start20));
    expect(tester.getRect(seg16).width, greaterThan(start16));

    await tester.pumpAndSettle();
    expect(
      find.descendant(of: bits, matching: find.text('20 bit')),
      findsNothing,
    );
    final final16 = tester.getRect(seg16).width;
    final final24 = tester.getRect(seg24).width;
    expect(final16, greaterThan(start16));
    expect((final16 - final24).abs(), lessThan(1.5));

    await tester.tap(find.byKey(const ValueKey('mode-mlp-batch')));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 80));

    expect(tester.takeException(), isNull);
    final clip20In = find
        .ancestor(of: seg20, matching: find.byType(ClipRect))
        .first;
    final mid20InWidth = tester.getRect(clip20In).width;
    expect(mid20InWidth, greaterThan(0));
    expect(mid20InWidth, lessThan(start20));
    expect(tester.getRect(seg16).width, lessThan(final16));

    await tester.pumpAndSettle();
    expect(seg20, findsOneWidget);
    expect((tester.getRect(seg20).width - start20).abs(), lessThan(1.5));
  });

  testWidgets(
    'switching between LPCM/MLP and Import MLP animates format and note smoothly',
    (tester) async {
      tester.view.physicalSize = const Size(500, 1000);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      final controller = await _controller();
      addTearDown(controller.dispose);
      controller.settings.audioMode = 'lpcm';
      await tester.pumpWidget(
        MaterialApp(
          home: AnimatedBuilder(
            animation: controller,
            builder: (context, _) => Scaffold(
              body: SingleChildScrollView(
                child: AudioSection(controller: controller),
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      final strings = controller.strings;
      final noteCard = find.byType(NoteCard);
      final sectionFormat = find.text(strings.sectionFormat);
      final bits = find.byKey(const ValueKey('bits-group'));

      final noteTopBefore = tester.getTopLeft(noteCard.first).dy;
      final formatTopBefore = tester.getTopLeft(sectionFormat).dy;

      await tester.tap(find.byKey(const ValueKey('mode-external')));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 80));

      expect(tester.takeException(), isNull);
      expect(
        (tester.getTopLeft(noteCard.first).dy - noteTopBefore).abs(),
        lessThan(2.0),
      );
      final formatTopEnterMid = tester.getTopLeft(sectionFormat).dy;
      expect(formatTopEnterMid, greaterThan(formatTopBefore));

      await tester.pumpAndSettle();
      final formatTopExternal = tester.getTopLeft(sectionFormat).dy;
      expect(formatTopExternal, greaterThan(formatTopEnterMid));
      expect(
        find.descendant(of: bits, matching: find.text('20 bit')),
        findsNothing,
      );
      expect(
        find.descendant(of: bits, matching: find.text('16 bit')),
        findsOneWidget,
      );
      expect(
        find.descendant(of: bits, matching: find.text('24 bit')),
        findsOneWidget,
      );

      await tester.tap(find.byKey(const ValueKey('mode-lpcm')));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 80));

      expect(tester.takeException(), isNull);
      expect(
        (tester.getTopLeft(noteCard.first).dy - noteTopBefore).abs(),
        lessThan(2.0),
      );
      final formatTopExitMid = tester.getTopLeft(sectionFormat).dy;
      expect(formatTopExitMid, lessThan(formatTopExternal));
      expect(formatTopExitMid, greaterThan(formatTopBefore));

      await tester.pumpAndSettle();
      expect(
        (tester.getTopLeft(sectionFormat).dy - formatTopBefore).abs(),
        lessThan(1.5),
      );
    },
  );
  testWidgets('directory field taps open the Android system picker', (
    tester,
  ) async {
    final controller = await _controller();
    addTearDown(controller.dispose);
    const channel = MethodChannel('dvda/platform');
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, (
      call,
    ) async {
      if (call.method == 'pickDirectory') {
        return <String, Object?>{
          'displayPath': '/sdcard/Audio',
          'nativePath': '',
          'treeUri':
              'content://com.android.externalstorage.documents/tree/primary%3AAudio',
        };
      }
      return null;
    });
    addTearDown(() {
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        channel,
        null,
      );
    });
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: SingleChildScrollView(
            child: BasicsSection(controller: controller),
          ),
        ),
      ),
    );

    // The whole source row opens the system picker; there is no free-text
    // path entry that could bypass SAF.
    final source = find.byKey(const ValueKey('source-folder'));
    expect(
      find.descendant(of: source, matching: find.byType(TextField)),
      findsNothing,
    );
    await tester.tap(source);
    await tester.pump();
    // The first selection must take effect immediately; the mirror is only
    // built when a task starts.
    expect(controller.settings.source, '/sdcard/Audio');
    expect(
      controller.settings.sourceTreeUri,
      'content://com.android.externalstorage.documents/tree/primary%3AAudio',
    );
    expect(controller.settings.sourceStagingPath, isEmpty);
    expect(controller.settings.sourceMirrorDirty, isTrue);
  });

  testWidgets('menu fonts stay under advanced settings like Windows', (
    tester,
  ) async {
    final controller = await _controller();
    addTearDown(controller.dispose);
    await tester.pumpWidget(
      MaterialApp(
        home: AnimatedBuilder(
          animation: controller,
          builder: (context, _) => Scaffold(
            body: SingleChildScrollView(
              child: MenuSection(controller: controller),
            ),
          ),
        ),
      ),
    );
    final strings = controller.strings;
    expect(find.byType(Slider), findsNothing);
    expect(find.text(strings.menuStills), findsNothing);
    controller.update(() => controller.settings.menu = true);
    await tester.pump();
    expect(find.byType(Slider), findsOneWidget);
    expect(find.text(strings.menuStills), findsOneWidget);
    expect(find.text(strings.fontSc), findsNothing);
    expect(find.text(strings.fontJp), findsNothing);

    controller.update(() => controller.settings.advanced = true);
    await tester.pump();
    expect(find.text(strings.fontSc), findsOneWidget);
    expect(find.text(strings.fontJp), findsOneWidget);
    expect(find.text(strings.fontKr), findsOneWidget);
    for (final key in <String>['sc', 'jp', 'kr']) {
      expect(find.byKey(ValueKey('font-$key')), findsOneWidget);
    }
  });

  testWidgets('portrait bottom bar fits and task actions stay labeled', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(393, 850);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    final controller = await _controller();
    addTearDown(controller.dispose);
    await tester.pumpWidget(
      MaterialApp(home: HomeScreen(controller: controller)),
    );
    final strings = controller.strings;

    expect(find.text(strings.actionBuild), findsOneWidget);
    expect(tester.takeException(), isNull);

    await tester.tap(find.text(strings.tabTask));
    await tester.pumpAndSettle();
    expect(find.text(strings.actionOpenOutput), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('phone build button hides while scrolling down', (
    tester,
  ) async {
    // The floating button must never sit over a control the user is
    // scrolling toward; it returns on scroll up.
    tester.view.physicalSize = const Size(393, 850);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    final controller = await _controller();
    addTearDown(controller.dispose);
    await tester.pumpWidget(
      MaterialApp(home: HomeScreen(controller: controller)),
    );
    await tester.pumpAndSettle();
    bool fabVisible() =>
        tester.widget<ExpressiveFab>(find.byType(ExpressiveFab)).visible;

    expect(fabVisible(), isTrue);
    final page = find.byType(Scrollable).first;
    final gesture = await tester.startGesture(tester.getCenter(page));
    await gesture.moveBy(const Offset(0, -120));
    await tester.pump();
    await gesture.moveBy(const Offset(0, -120));
    await tester.pump();
    expect(fabVisible(), isFalse);
    await gesture.moveBy(const Offset(0, 60));
    await tester.pump();
    expect(fabVisible(), isTrue);
    await gesture.up();
    await tester.pumpAndSettle();
  });

  testWidgets('a small scroll keeps the build button in place', (tester) async {
    // Leaving on the first scrolled pixel makes the button feel twitchy; it
    // only starts to go once the page has actually moved.
    tester.view.physicalSize = const Size(393, 850);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    final controller = await _controller();
    addTearDown(controller.dispose);
    await tester.pumpWidget(
      MaterialApp(home: HomeScreen(controller: controller)),
    );
    await tester.pumpAndSettle();
    bool fabVisible() =>
        tester.widget<ExpressiveFab>(find.byType(ExpressiveFab)).visible;

    final page = find.byType(Scrollable).first;
    final gesture = await tester.startGesture(tester.getCenter(page));
    await gesture.moveBy(const Offset(0, -6));
    await tester.pump();
    expect(fabVisible(), isTrue);
    await gesture.moveBy(const Offset(0, -40));
    await tester.pump();
    expect(fabVisible(), isFalse);
    await gesture.up();
    await tester.pumpAndSettle();
  });

  testWidgets('the build button travels out instead of blinking out', (
    tester,
  ) async {
    // A fast effects spring drops most of the fade in the first frames, which
    // reads as the button blinking away; the exit has to stay readable.
    tester.view.physicalSize = const Size(393, 850);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    final controller = await _controller();
    addTearDown(controller.dispose);
    await tester.pumpWidget(
      MaterialApp(home: HomeScreen(controller: controller)),
    );
    await tester.pumpAndSettle();

    double fabOpacity() => tester
        .widget<Opacity>(
          find.descendant(
            of: find.byType(ExpressiveFab),
            matching: find.byType(Opacity),
          ),
        )
        .opacity;

    expect(fabOpacity(), 1);
    final page = find.byType(Scrollable).first;
    final gesture = await tester.startGesture(tester.getCenter(page));
    await gesture.moveBy(const Offset(0, -120));
    await tester.pump();

    final samples = <double>[fabOpacity()];
    for (var frame = 0; frame < 30; frame++) {
      await tester.pump(const Duration(milliseconds: 16));
      samples.add(fabOpacity());
    }
    await gesture.up();

    // The first frames barely move, then the fade spreads over many frames.
    expect(samples[1], greaterThan(0.9));
    expect(samples[6], greaterThan(0.2));
    expect(samples[12], lessThan(0.6));
    expect(samples.last, lessThan(0.02));
    expect(
      samples.where((value) => value > 0.02 && value < 0.98).length,
      greaterThanOrEqualTo(8),
    );
    for (var index = 1; index < samples.length; index++) {
      expect(
        samples[index],
        lessThanOrEqualTo(samples[index - 1] + 0.001),
        reason: 'frame $index got more visible again',
      );
    }
    await tester.pumpAndSettle();
  });

  testWidgets('author page exposes the bundled project license', (
    tester,
  ) async {
    final controller = await _controller();
    addTearDown(controller.dispose);
    await tester.pumpWidget(
      MaterialApp(home: HomeScreen(controller: controller)),
    );
    final strings = controller.strings;

    await tester.tap(find.byIcon(Icons.settings_outlined));
    await tester.pumpAndSettle();
    final about = find.byKey(const ValueKey('about'));
    await tester.scrollUntilVisible(
      about,
      200,
      scrollable: find.byType(Scrollable).last,
    );
    await tester.pumpAndSettle();
    await tester.tap(about);
    await tester.pumpAndSettle();

    expect(find.text('Yuzuriha03'), findsOneWidget);
    await tester.scrollUntilVisible(
      find.text('THIRD-PARTY'),
      200,
      scrollable: find.byType(Scrollable).last,
    );
    await tester.pumpAndSettle();
    expect(find.text(strings.bundledLicenses), findsOneWidget);
    // Entries name the license, never the file it ships in.
    expect(find.text('LICENSE'), findsOneWidget);
    expect(find.text('THIRD-PARTY'), findsOneWidget);
    expect(find.text('THIRD-PARTY.en'), findsOneWidget);
    expect(find.textContaining('.txt'), findsNothing);
    expect(find.text(strings.ffmpegLicenses), findsOneWidget);

    await tester.ensureVisible(find.text('LICENSE'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('LICENSE'));
    await tester.pumpAndSettle();
    expect(find.text('LICENSE'), findsOneWidget);
    expect(find.textContaining('GNU GENERAL PUBLIC LICENSE'), findsWidgets);
  });

  testWidgets('advanced switch lives in the settings page', (tester) async {
    final controller = await _controller();
    addTearDown(controller.dispose);
    await tester.pumpWidget(
      MaterialApp(home: HomeScreen(controller: controller)),
    );
    final strings = controller.strings;

    expect(
      find.byKey(const ValueKey('advanced-settings-switch')),
      findsNothing,
    );
    await tester.tap(find.byIcon(Icons.settings_outlined));
    await tester.pumpAndSettle();
    final advanced = find.byKey(const ValueKey('advanced-settings-switch'));
    final cleanup = find.byKey(const ValueKey('discard-and-cleanup'));
    await tester.scrollUntilVisible(
      advanced,
      200,
      scrollable: find.byType(Scrollable).last,
    );
    await tester.pumpAndSettle();
    expect(advanced, findsOneWidget);
    expect(find.text(strings.advancedSettingsHint), findsOneWidget);
    await tester.tap(advanced);
    await tester.pumpAndSettle();
    expect(controller.settings.advanced, isTrue);
    await tester.scrollUntilVisible(
      cleanup,
      200,
      scrollable: find.byType(Scrollable).last,
    );
    expect(cleanup, findsOneWidget);
    expect(find.text(strings.cleanupInternalCaches), findsNothing);
    expect(find.text(strings.discardProgress), findsNothing);
    expect(find.text(strings.isoPrefix), findsNothing);
    await tester.pageBack();
    await tester.pumpAndSettle();
    await tester.scrollUntilVisible(
      find.text(strings.isoPrefix),
      200,
      scrollable: find.byType(Scrollable).first,
    );
    expect(find.text(strings.isoPrefix), findsOneWidget);
    expect(
      find.byKey(const ValueKey('advanced-settings-switch')),
      findsNothing,
    );
  });

  testWidgets('merged discard and cleanup lives in the settings page', (
    tester,
  ) async {
    final controller = await _controller();
    addTearDown(controller.dispose);
    await tester.pumpWidget(
      MaterialApp(home: HomeScreen(controller: controller)),
    );
    final strings = controller.strings;

    await tester.tap(find.byIcon(Icons.settings_outlined));
    await tester.pumpAndSettle();

    final tile = find.byKey(const ValueKey('discard-and-cleanup'));
    expect(tile, findsOneWidget);
    expect(find.text(strings.cleanupInternalCaches), findsNothing);
    expect(find.text(strings.discardProgress), findsNothing);

    await tester.ensureVisible(tile);
    await tester.pumpAndSettle();
    await tester.tap(tile);
    await tester.pumpAndSettle();

    expect(find.text(strings.discardAndCleanupBody), findsWidgets);
    expect(find.text(strings.discardAndCleanupAction), findsOneWidget);
    await tester.tap(find.text(strings.cancel).last);
    await tester.pumpAndSettle();
  });

  testWidgets(
    'starting a build locks navigation and cancel disables after request',
    (tester) async {
      SharedPreferences.setMockInitialValues(<String, Object>{});
      final controller = FakeRunningController(
        settings: AppSettings(),
        store: await SettingsStore.open(),
        platform: PlatformService(),
      );
      addTearDown(controller.dispose);
      await tester.pumpWidget(
        MaterialApp(home: HomeScreen(controller: controller)),
      );
      final strings = controller.strings;

      await tester.tap(find.text(strings.actionBuild));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 300));
      expect(find.byType(TaskSection), findsOneWidget);
      await tester.tap(
        find.descendant(
          of: find.byType(NavigationRail),
          matching: find.text(strings.tabSetup),
        ),
        warnIfMissed: false,
      );
      await tester.pump();
      expect(find.byType(TaskSection), findsOneWidget);

      final cancel = find
          .widgetWithText(FilledButton, strings.actionCancel)
          .first;
      expect(tester.widget<FilledButton>(cancel).onPressed, isNotNull);
      await tester.tap(cancel);
      await tester.pump();
      expect(tester.widget<FilledButton>(cancel).onPressed, isNull);
      expect(controller.stopRequested, isTrue);
    },
  );

  testWidgets(
    'running back action asks before cancelling and theme remains available',
    (tester) async {
      SharedPreferences.setMockInitialValues(<String, Object>{});
      final controller = FakeRunningController(
        settings: AppSettings(),
        store: await SettingsStore.open(),
        platform: PlatformService(),
      );
      addTearDown(controller.dispose);
      await tester.pumpWidget(
        MaterialApp(home: HomeScreen(controller: controller)),
      );
      final strings = controller.strings;

      await tester.tap(find.byIcon(Icons.settings_outlined));
      await tester.pumpAndSettle();
      await tester.tap(
        find.descendant(
          of: find.byKey(const ValueKey('theme-group')),
          matching: find.text(strings.themeOptionLight),
        ),
      );
      await tester.pumpAndSettle();
      expect(controller.settings.theme, 'light');
      await tester.pageBack();
      await tester.pumpAndSettle();

      await tester.tap(find.text(strings.actionBuild));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 300));
      await tester.binding.handlePopRoute();
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 300));
      expect(find.text(strings.runningConfirm), findsOneWidget);

      await tester.tap(find.text(strings.stopAndExit));
      await tester.pumpAndSettle();
      expect(controller.stopRequested, isTrue);
      expect(controller.running, isFalse);
    },
  );

  test(
    'task profile uses SAF mappings while saved profile stays portable',
    () async {
      final controller = await _controller();
      addTearDown(controller.dispose);
      controller.settings.appFilesDir = '/data/user/999/com.dvda.maker/files';
      controller.settings.appWorkDir =
          '/data/user/999/com.dvda.maker/files/build';
      controller.settings.sourceStagingPath =
          '/data/user/999/com.dvda.maker/files/saf-mirror/source';
      controller.settings.finalTreeUri = 'content://documents/tree/output';
      controller.settings.finalDir = '/sdcard/Download/out';
      controller.settings.externalStagingPath =
          '/data/user/999/com.dvda.maker/files/saf-mirror/external';
      controller.settings.source = '/sdcard/Music';

      final task =
          jsonDecode(controller.buildTaskProfileJson()) as Map<String, dynamic>;
      final taskValues = task['Values'] as Map<String, dynamic>;
      expect(
        taskValues['DVDA_SRC'],
        '/data/user/999/com.dvda.maker/files/saf-mirror/source',
      );
      expect(
        taskValues['DVDA_BUILD_DIR'],
        '/data/user/999/com.dvda.maker/files/build',
      );
      // The shared sequence owns the real task-local delivery folder; the
      // profile never points Rust at the app-private output directory.
      expect(taskValues['DVDA_FINAL_DIR'], isEmpty);
      expect(taskValues['DVDA_FINAL_DISPLAY_DIR'], '/sdcard/Download/out');
      // Session-only source display path for shared log/diagnostic mapping.
      expect(taskValues['DVDA_SRC_DISPLAY_DIR'], '/sdcard/Music');
      expect(
        taskValues['DVDA_MLP_EXTERNAL_DIR'],
        '/data/user/999/com.dvda.maker/files/saf-mirror/external',
      );

      final saved =
          jsonDecode(controller.buildProfileJson()) as Map<String, dynamic>;
      final savedValues = saved['Values'] as Map<String, dynamic>;
      expect(savedValues['DVDA_SRC'], '/sdcard/Music');
      expect(savedValues['DVDA_FINAL_DIR'], '/sdcard/Download/out');
    },
  );

  testWidgets('initialize drops staging paths from another app sandbox', (
    tester,
  ) async {
    final controller = await _controller();
    addTearDown(controller.dispose);
    controller.settings.sourceStagingPath =
        '/data/user/0/com.dvda.maker/files/saf-mirror/old';
    controller.settings.externalStagingPath =
        '/data/user/0/com.dvda.maker/files/saf-links/old';
    controller.settings.sourceTreeUri = 'content://documents/tree/source';
    controller.settings.fontSc = '/sdcard/fonts/unreadable.ttf';
    controller.settings.fontJp =
        '/data/user/999/com.dvda.maker/files/fonts/jp.ttf';
    const channel = MethodChannel('dvda/platform');
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, (
      call,
    ) async {
      if (call.method == 'appPaths') {
        return <String, Object?>{
          'filesDir': '/data/user/999/com.dvda.maker/files',
          'buildDir': '/data/user/999/com.dvda.maker/files/build',
        };
      }
      return null;
    });
    addTearDown(() {
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        channel,
        null,
      );
    });

    await controller.initialize();

    expect(controller.settings.sourceStagingPath, isEmpty);
    expect(controller.settings.externalStagingPath, isEmpty);
    expect(
      controller.settings.appWorkDir,
      '/data/user/999/com.dvda.maker/files/build',
    );
    expect(controller.settings.sourceTreeUri, isNotEmpty);
    // A stale public font path falls back to the shared platform default.
    expect(controller.settings.fontSc, isEmpty);
    expect(
      controller.settings.fontJp,
      '/data/user/999/com.dvda.maker/files/fonts/jp.ttf',
    );
  });

  testWidgets('an empty staging path is rebuilt from its SAF grant', (
    tester,
  ) async {
    final controller = await _controller(
      bridgeRunProfile: _bridgeOk,
      bridgeValidateProfile: _noIssues,
    );
    addTearDown(controller.dispose);
    controller.settings.finalTreeUri = 'content://tree/output';
    controller.settings.sourceStagingPath = '';
    controller.settings.sourceTreeUri = 'content://documents/tree/source';
    var relinked = false;
    const channel = MethodChannel('dvda/platform');
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, (
      call,
    ) async {
      if (call.method == 'ensureSourceLink') {
        relinked = true;
        return <String, Object?>{
          'displayPath': '/sdcard/Music',
          'nativePath': '/data/user/0/com.dvda.maker/files/saf-mirror/rebuilt',
          'treeUri': 'content://documents/tree/source',
        };
      }
      return null;
    });
    addTearDown(() {
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        channel,
        null,
      );
    });

    final outcome = await controller.runAction('build_restart');

    expect(relinked, isTrue);
    expect(
      controller.settings.sourceStagingPath,
      '/data/user/0/com.dvda.maker/files/saf-mirror/rebuilt',
    );
    expect(outcome?.ok, isTrue);
    expect(outcome?.message, 'done');
  });

  testWidgets('a freshly picked folder rebuilds its mirror before the task', (
    tester,
  ) async {
    final controller = await _controller(
      bridgeRunProfile: _bridgeOk,
      bridgeValidateProfile: _noIssues,
    );
    addTearDown(controller.dispose);
    controller.settings.finalTreeUri = 'content://tree/output';
    controller.settings.appFilesDir = '/data/user/0/com.dvda.maker/files';
    controller.settings.sourceTreeUri = 'content://documents/tree/source';
    controller.settings.sourceStagingPath = '';
    controller.settings.sourceMirrorDirty = true;
    var rebuilt = false;
    const channel = MethodChannel('dvda/platform');
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, (
      call,
    ) async {
      if (call.method == 'linkDirectory') {
        rebuilt = true;
        return <String, Object?>{
          'displayPath': '/sdcard/Music',
          'nativePath': '/data/user/0/com.dvda.maker/files/saf-mirror/rebuilt',
          'treeUri': 'content://documents/tree/source',
        };
      }
      return null;
    });
    addTearDown(() {
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        channel,
        null,
      );
    });

    final outcome = await controller.runAction('build_restart');

    expect(rebuilt, isTrue);
    expect(
      controller.settings.sourceStagingPath,
      '/data/user/0/com.dvda.maker/files/saf-mirror/rebuilt',
    );
    expect(controller.settings.sourceMirrorDirty, isFalse);
    expect(outcome?.ok, isTrue);
    expect(outcome?.message, 'done');
  });

  testWidgets(
    'shared profile validation issues are surfaced without SAF work',
    (tester) async {
      final controller = await _controller(
        bridgeValidateProfile: (valuesJson, forTask) =>
            const <ProfileIssueView>[
              ProfileIssueView(
                key: 'DVDA_MENU_FONT',
                code: 'MENU_FONT_UNAVAILABLE',
              ),
            ],
        bridgeIssueMessage: (language, code) => 'menu font unavailable',
      );
      addTearDown(controller.dispose);
      controller.settings.finalTreeUri = 'content://tree/output';
      controller.settings.sourceStagingPath = '';
      controller.settings.sourceTreeUri = 'content://documents/tree/source';
      var relinked = false;
      const channel = MethodChannel('dvda/platform');
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, (
        call,
      ) async {
        if (call.method == 'ensureSourceLink') {
          relinked = true;
        }
        return null;
      });
      addTearDown(() {
        tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          channel,
          null,
        );
      });

      final outcome = await controller.runAction('build_restart');

      expect(outcome?.ok, isFalse);
      expect(outcome?.message, 'menu font unavailable');
      expect(relinked, isFalse);
    },
  );

  testWidgets('a broken SAF mirror reports the platform reason', (
    tester,
  ) async {
    final controller = await _controller();
    addTearDown(controller.dispose);
    controller.settings.finalTreeUri = 'content://tree/output';
    controller.settings.appFilesDir = '/data/user/0/com.dvda.maker/files';
    controller.settings.sourceTreeUri = 'content://documents/tree/broken';
    controller.settings.sourceStagingPath = '';
    const channel = MethodChannel('dvda/platform');
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, (
      call,
    ) async {
      if (call.method == 'ensureSourceLink') {
        throw PlatformException(
          code: 'SAF_MIRROR',
          message: 'Cannot read the file broken.flac',
        );
      }
      return null;
    });
    addTearDown(() {
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        channel,
        null,
      );
    });

    final outcome = await controller.runAction('build_restart');

    expect(outcome?.ok, isFalse);
    expect(outcome?.message, contains('Cannot read the file broken.flac'));
    expect(controller.isRunning, isFalse);
    expect(controller.settings.sourceStagingPath, isEmpty);
  });

  testWidgets('app path initialization failure stays readable', (tester) async {
    final controller = await _controller();
    addTearDown(controller.dispose);
    controller.settings.finalTreeUri = 'content://tree/output';
    // An unmocked platform channel would never answer inside the fake-async
    // widget-test zone, so surface the failure through an explicit exception.
    const channel = MethodChannel('dvda/platform');
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, (
      call,
    ) async {
      if (call.method == 'appPaths') {
        throw PlatformException(
          code: 'APP_PATHS',
          message: 'app-private directories are unavailable',
        );
      }
      return null;
    });
    addTearDown(() {
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        channel,
        null,
      );
    });

    await controller.initialize();
    expect(controller.initError, isNotNull);
    controller.settings.sourceTreeUri = 'content://documents/tree/source';
    final outcome = await controller.runAction('build_restart');

    expect(outcome?.ok, isFalse);
    expect(outcome?.message, contains('app-private'));
    expect(await controller.checkUnfinished(), isFalse);
  });

  test('unfinished progress is detected from the bridge status payload', () {
    const unfinished =
        '{"Ok":true,"Message":"{\\"Ok\\":true,\\"Unfinished\\":true}",'
        '"Diagnostics":null,"Log":"","ProgressDone":0,"ProgressTotal":100}';
    const finished =
        '{"Ok":true,"Message":"{\\"Ok\\":true,\\"Unfinished\\":false}",'
        '"Diagnostics":null,"Log":"","ProgressDone":0,"ProgressTotal":100}';

    expect(AppController.unfinishedFromStatus(unfinished), isTrue);
    expect(AppController.unfinishedFromStatus(finished), isFalse);
    expect(
      AppController.unfinishedFromStatus('{"Ok":true,"Unfinished":true}'),
      isTrue,
    );
    expect(AppController.unfinishedFromStatus('not json'), isFalse);
  });

  test('pending delivery exposes exactly the task-local export folder', () {
    final pending = TaskOutcome.parse(
      '{"Ok":true,"FinalDirectory":"/data/user/0/com.dvda.maker/files/build/unfinished-task/deliver"}',
    );
    expect(
      pending.deliveryDirectory,
      '/data/user/0/com.dvda.maker/files/build/unfinished-task/deliver',
    );
    final delivered = TaskOutcome.parse('{"Ok":true,"FinalDirectory":null}');
    expect(delivered.deliveryDirectory, isNull);
    expect(TaskOutcome.parse('{"Ok":true}').deliveryDirectory, isNull);
  });

  test('build validation requires SAF source and output selections', () async {
    final controller = await _controller();
    addTearDown(controller.dispose);

    final missingSource = await controller.runAction('build');
    expect(missingSource?.ok, isFalse);
    expect(missingSource?.message, controller.strings.selectSourceRequired);

    controller.settings.sourceStagingPath =
        '/data/user/0/com.dvda.maker/files/linked';
    final missingOutput = await controller.runAction('build');
    expect(missingOutput?.ok, isFalse);
    expect(missingOutput?.message, controller.strings.selectFinalRequired);
  });

  testWidgets('task progress shows readable text plus a percentage only', (
    tester,
  ) async {
    SharedPreferences.setMockInitialValues(<String, Object>{});
    final controller = FakeRunningController(
      settings: AppSettings(),
      store: await SettingsStore.open(),
      platform: PlatformService(),
    );
    addTearDown(controller.dispose);
    controller.running = true;
    controller.fakeProgressText = '打包 ISO，光盘： 2/149';
    controller.fakePercent = 65;
    await tester.pumpWidget(
      MaterialApp(
        // Production keeps TaskSection inside home_screen's scroll view; the
        // widget test supplies the same scrolling host explicitly.
        home: Scaffold(
          body: SingleChildScrollView(
            child: TaskSection(controller: controller),
          ),
        ),
      ),
    );

    expect(find.text('65%'), findsOneWidget);
    final detail = tester.widget<Text>(find.text('打包 ISO，光盘： 2/149'));
    expect(detail.maxLines, 1);
    expect(detail.overflow, TextOverflow.ellipsis);
    final texts = tester
        .widgetList<Text>(find.byType(Text))
        .map((widget) => widget.data ?? '')
        .join('\n');
    expect(texts, isNot(contains('{"Action"')));
    expect(texts, isNot(contains('[TASK]')));
    expect(
      RegExp(r'\b\d+\s*/\s*100\b').hasMatch(texts),
      isFalse,
      reason: texts,
    );
    expect(texts, isNot(contains('/100')));
  });

  test('statistics uses Windows elapsed time and problem count format', () {
    final strings = AppStrings.forCode('en');
    expect(strings.statistics(3661, 2), 'Elapsed 1:01:01 · Notices 2');
  });

  test('license text drops in-paragraph breaks and keeps paragraph gaps', () {
    const source = 'first line\nsecond line\n\n  indented third\n\nlast';
    expect(
      reflowLicenseText(source),
      'first line second line\n\nindented third\n\nlast',
    );
  });

  test('license text drops in-paragraph breaks and keeps paragraph gaps', () {
    const source = 'first line\nsecond line\n\n  indented third\n\nlast';
    expect(
      reflowLicenseText(source),
      'first line second line\n\nindented third\n\nlast',
    );
  });

  test('license bodies and notices reflow while third-party summaries stay fixed', () {
    expect(reflowsLicenseText('assets/licenses/LICENSE.txt'), isTrue);
    expect(reflowsLicenseText('assets/licenses/FFMPEG-LICENSE.txt'), isTrue);
    expect(reflowsLicenseText('assets/licenses/NOTICE-Menu.txt'), isTrue);
    expect(reflowsLicenseText('assets/licenses/NOTICE-Image.txt'), isTrue);
    expect(reflowsLicenseText('assets/licenses/THIRD-PARTY.txt'), isFalse);
    expect(reflowsLicenseText('assets/licenses/THIRD-PARTY.en.txt'), isFalse);
  });

  test('notice reflow preserves dividers, banners, and list boundaries', () {
    const source = '''
========================================================================
adler2 2.0.1 — 0BSD OR MIT OR Apache-2.0

--- LICENSE-MIT ---
Permission is hereby granted,
free of charge, to any person.

------------------------------------------------------------------------
MIT body line one
MIT body line two
------------------------------------------------------------------------

   * Redistributions of source code must retain
the notice.
   * Redistributions in binary form must reproduce
the notice.

    4. Redistribution. You may reproduce copies provided that you meet the following conditions:
        (a) You must give recipients a copy; and
        (b) You must mark modified files.

released under section
7. This requirement modifies section 4.

offer you this license, and
(2) keep all notices intact.
''';
    expect(
      reflowLicenseText(source),
      '========================================================================\n'
      'adler2 2.0.1 — 0BSD OR MIT OR Apache-2.0\n\n'
      '--- LICENSE-MIT ---\n'
      'Permission is hereby granted, free of charge, to any person.\n\n'
      '------------------------------------------------------------------------\n'
      'MIT body line one MIT body line two\n'
      '------------------------------------------------------------------------\n\n'
      '* Redistributions of source code must retain the notice.\n'
      '* Redistributions in binary form must reproduce the notice.\n\n'
      '4. Redistribution. You may reproduce copies provided that you meet the following conditions:\n'
      '(a) You must give recipients a copy; and\n'
      '(b) You must mark modified files.\n\n'
      'released under section 7. This requirement modifies section 4.\n\n'
      'offer you this license, and (2) keep all notices intact.',
    );
  });

  test('MLP mode label omits batch suffix in all languages', () {
    for (final code in <String>['en', 'zh-CN', 'zh-TW', 'ja', 'ko']) {
      expect(AppStrings.forCode(code).modeMlp, 'MLP');
    }
  });
}
