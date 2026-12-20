import 'dart:async';

import 'package:dvda_maker/src/app.dart';
import 'package:dvda_maker/src/localization/app_strings.dart';
import 'package:dvda_maker/src/models/app_settings.dart';
import 'package:dvda_maker/src/models/profile_catalog.dart';
import 'package:dvda_maker/src/services/platform_service.dart';
import 'package:dvda_maker/src/services/settings_store.dart';
import 'package:dvda_maker/src/services/update_service.dart';
import 'package:dvda_maker/src/theme/app_theme.dart';
import 'package:dvda_maker/src/ui/author_credits_page.dart';
import 'package:dvda_maker/src/ui/sections/audio_section.dart';
import 'package:dvda_maker/src/ui/sections/basics_section.dart';
import 'package:dvda_maker/src/ui/settings_page.dart';
import 'package:dvda_maker/src/ui/update_host.dart';
import 'package:dvda_maker/src/ui/widgets/expressive.dart';
import 'package:dvda_maker/src/ui/widgets/motion.dart';
import 'package:dvda_maker/src/ui/widgets/page_header.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'gui_behavior_test.dart' show FakeRunningController;
import 'profile_catalog_fixture.dart';

class _Updates extends UpdateService {
  _Updates()
    : super(
        platform: PlatformService(),
        updateApiUrls: () => throw StateError('Unexpected network request'),
        selectUpdate: (_, _) => null,
      );

  final version = Completer<AppVersion>();
  final result = Completer<UpdateCheckResult>();
  bool visible = false;

  @override
  AppVersion? appVersion;

  @override
  Future<String?> loadCurrentVersion() async {
    appVersion = await version.future;
    return appVersion?.version;
  }

  @override
  Future<UpdateCheckResult> check({required bool manual}) => result.future;

  @override
  String? get noticeVersion => visible ? '2.0' : null;

  @override
  bool get inAppNotice => visible;

  void toggle() {
    visible = !visible;
    notifyListeners();
  }
}

class _Licenses extends CachingAssetBundle {
  final content = Completer<String>();
  int reads = 0;

  @override
  Future<String> loadString(String key, {bool cache = true}) {
    reads++;
    return content.future;
  }

  @override
  Future<ByteData> load(String key) => throw StateError(key);
}

Future<FakeRunningController> _controller() async {
  SharedPreferences.setMockInitialValues({});
  final controller = FakeRunningController(
    settings: AppSettings()
      ..language = 'en'
      ..theme = 'light',
    platform: PlatformService(),
    store: await SettingsStore.open(),
  );
  addTearDown(controller.dispose);
  return controller;
}

void main() {
  setUpAll(() => ProfileCatalog.install(testCatalog()));
  const strings = AppStrings.english;

  testWidgets(
    'a banner transfers the status inset gradually even on reversal',
    (tester) async {
      final service = _Updates();
      addTearDown(service.dispose);
      const content = ValueKey('content');
      await tester.pumpWidget(
        MaterialApp(
          home: MediaQuery(
            data: const MediaQueryData(
              viewPadding: EdgeInsets.only(top: 42),
              padding: EdgeInsets.only(top: 42),
            ),
            child: UpdateHost(
              service: service,
              strings: strings,
              child: const SafeArea(child: SizedBox.expand(key: content)),
            ),
          ),
        ),
      );
      final marker = find.byKey(content);
      final element = tester.element(marker);
      double top() => tester.getTopLeft(marker).dy;
      expect(top(), 42);
      service.toggle();
      await tester.pump();
      expect(top(), 42);
      await tester.pump(const Duration(milliseconds: 48));
      final partial = top();
      expect(partial, greaterThan(42));
      service.toggle();
      await tester.pump();
      expect(top(), closeTo(partial, 0.01));
      await tester.pumpAndSettle();
      expect(top(), 42);
      service.toggle();
      await tester.pumpAndSettle();
      final open = top();
      expect(open, greaterThan(partial));
      final banner = find.ancestor(
        of: find.byIcon(Icons.system_update_rounded),
        matching: find.byType(Material),
      );
      expect(
        tester.widget<Material>(banner.first).animationDuration,
        Duration.zero,
      );
      service.toggle();
      await tester.pump();
      expect(top(), open);
      await tester.pump(const Duration(milliseconds: 36));
      expect(top(), inExclusiveRange(42, open));
      await tester.pumpAndSettle();
      expect(top(), 42);
      expect(tester.element(marker), same(element));
    },
  );

  testWidgets('the About version grows in and checking keeps a 48dp slot', (
    tester,
  ) async {
    final service = _Updates();
    addTearDown(service.dispose);
    await tester.pumpWidget(
      MaterialApp(
        home: AuthorCreditsPage(strings: strings, updateService: service),
      ),
    );
    await tester.pumpAndSettle();
    double developerY() => tester.getTopLeft(find.text(strings.developer)).dy;
    final before = developerY();
    service.version.complete(
      const AppVersion(version: '1.3.3', buildNumber: 7),
    );
    await tester.pump();
    await tester.pump();
    expect(developerY(), closeTo(before, 0.1));
    await tester.pump(const Duration(milliseconds: 48));
    final middle = developerY();
    await tester.pumpAndSettle();
    expect(find.text('v1.3.3 (7)'), findsOneWidget);
    expect(middle, inExclusiveRange(before, developerY()));
    final check = find.byTooltip(strings.updateCheck);
    await tester.ensureVisible(check);
    await tester.pumpAndSettle();
    final slot = find
        .ancestor(of: check, matching: find.byType(FadeScaleSwitch))
        .first;
    final original = tester.element(slot);
    final size = tester.getSize(slot);
    await tester.tap(check);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 56));
    final loading = find.byType(ExpressiveLoadingIndicator);
    final activeSlot = find
        .ancestor(of: loading, matching: find.byType(FadeScaleSwitch))
        .first;
    expect(tester.element(activeSlot), same(original));
    expect(tester.getSize(activeSlot), size);
    expect(size, const Size.square(48));
    expect(find.byIcon(Icons.refresh_rounded), findsOneWidget);
    service.result.complete(UpdateCheckResult.upToDate());
    await tester.pumpAndSettle();
    expect(find.byType(AlertDialog), findsOneWidget);
  });

  testWidgets('license content fades in without reloading on theme changes', (
    tester,
  ) async {
    final bundle = _Licenses();
    Future<void> show(Brightness mode) => tester.pumpWidget(
      MaterialApp(
        theme: ThemeData(brightness: mode),
        home: DefaultAssetBundle(
          bundle: bundle,
          child: const LicenseTextPage(asset: 'LICENSE.txt'),
        ),
      ),
    );
    await show(Brightness.light);
    final loading = find.byType(ExpressiveLoadingIndicator);
    expect(loading, findsOneWidget);
    final header = find
        .descendant(
          of: find.byType(PageHeader),
          matching: find.byType(Material),
        )
        .first;
    expect(
      tester.getCenter(loading).dy,
      closeTo(
        (tester.getBottomLeft(header).dy +
                tester.getSize(find.byType(Scaffold)).height) /
            2,
        1,
      ),
    );
    bundle.content.complete('Sample license');
    await tester.pump();
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 112));
    final label = find.text('Sample license');
    final alpha = find
        .ancestor(of: label, matching: find.byType(Opacity))
        .first;
    expect(tester.widget<Opacity>(alpha).opacity, inExclusiveRange(0.0, 1.0));
    await tester.pumpAndSettle();
    await show(Brightness.dark);
    await tester.pumpAndSettle();
    expect(label, findsOneWidget);
    expect(bundle.reads, 1);
  });

  testWidgets('the build lock releases its card and gap together', (
    tester,
  ) async {
    final controller = await _controller()
      ..running = true;
    await tester.pumpWidget(
      MaterialApp(
        home: SettingsPage(
          controller: controller,
          onOpenAbout: () {},
          onDiscardAndCleanup: () {},
          onOpenProfile: () {},
          onSaveProfile: () {},
        ),
      ),
    );
    await tester.pumpAndSettle();
    double sectionY() =>
        tester.getTopLeft(find.text(strings.sectionAppearance)).dy;
    final locked = sectionY();
    await controller.cancelAndWait();
    await tester.pump();
    expect(sectionY(), closeTo(locked, 0.1));
    await tester.pump(const Duration(milliseconds: 40));
    final during = sectionY();
    await tester.pumpAndSettle();
    expect(during, inExclusiveRange(sectionY(), locked));
    expect(find.text(strings.runningLocked), findsNothing);
  });

  testWidgets(
    'readiness checklist and summary animate independently of the page',
    (tester) async {
      final controller = await _controller();
      Future<void> show() => tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SingleChildScrollView(
              child: SizedBox(
                width: 390,
                child: ReadinessCard(
                  controller: controller,
                  onSelectTarget: (_) {},
                ),
              ),
            ),
          ),
        ),
      );
      await show();
      await tester.pumpAndSettle();
      final source = find.byKey(const ValueKey('readiness-step-sourceDir'));
      Color arrow() => tester
          .widget<Icon>(
            find.descendant(
              of: source,
              matching: find.byIcon(Icons.chevron_right_rounded),
            ),
          )
          .color!;
      double lineAlpha() =>
          tester
              .widget<Text>(
                find.descendant(of: source, matching: find.byType(Text)),
              )
              .style!
              .decorationColor
              ?.a ??
          0;
      final initialArrow = arrow();
      expect(lineAlpha(), 0);
      controller.settings
        ..source = 'src'
        ..sourceTreeUri = 'content://source';
      await show();
      await tester.pump(const Duration(milliseconds: 32));
      final midArrow = arrow();
      expect(midArrow, isNot(initialArrow));
      expect(lineAlpha(), inExclusiveRange(0, 128 / 255));
      expect(
        find.descendant(
          of: source,
          matching: find.byIcon(Icons.check_circle_rounded),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: source,
          matching: find.byIcon(Icons.radio_button_unchecked_rounded),
        ),
        findsOneWidget,
      );
      await tester.pumpAndSettle();
      expect(arrow(), isNot(midArrow));
      expect(lineAlpha(), closeTo(128 / 255, 0.001));
      controller.settings.audioMode = 'external';
      await show();
      await tester.pump(const Duration(milliseconds: 48));
      final external = find.byKey(const ValueKey('readiness-step-externalDir'));
      final row = find
          .ancestor(of: external, matching: find.byType(AnimatedReveal))
          .first;
      final partial = tester.getSize(row).height;
      final oldChip = find.byKey(const ValueKey('readiness-chip-bits'));
      final fading = find
          .ancestor(of: oldChip, matching: find.byType(Opacity))
          .first;
      expect(
        tester.widget<Opacity>(fading).opacity,
        inExclusiveRange(0.0, 1.0),
      );
      await tester.pumpAndSettle();
      expect(partial, inExclusiveRange(0, tester.getSize(row).height));
      expect(oldChip, findsNothing);
      controller.settings.audioMode = 'lpcm';
      await show();
      await tester.pump(const Duration(milliseconds: 30));
      expect(external, findsOneWidget);
      await tester.pumpAndSettle();
      expect(external, findsNothing);
      expect(oldChip, findsOneWidget);
    },
  );

  testWidgets(
    'typing custom capacity updates both labels without fading the summary',
    (tester) async {
      final controller = await _controller();
      controller.settings
        ..capacity = 2
        ..customBytes = '100000000';
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SingleChildScrollView(
              child: ListenableBuilder(
                listenable: controller,
                builder: (context, _) => BasicsSection(controller: controller),
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      final input = find.descendant(
        of: find.byKey(const ValueKey('capacity-tile')),
        matching: find.byType(EditableText),
      );
      final bits = find.byKey(const ValueKey('readiness-chip-bits'));
      final element = tester.element(bits);
      for (final gigabytes in [1, 10, 100]) {
        await tester.enterText(input, (gigabytes * 1000000000).toString());
        await tester.pump();
        await tester.pump(const Duration(milliseconds: 24));
        expect(tester.element(bits), same(element));
        final capacity = '$gigabytes.0 GB';
        for (final target in [
          bits,
          find.text(capacity),
          find.text(strings.capacitySummary(capacity)),
        ]) {
          final fade = find.ancestor(
            of: target,
            matching: find.byType(Opacity),
          );
          expect(tester.widget<Opacity>(fade.first).opacity, 1);
        }
      }
      await tester.pumpAndSettle();
    },
  );

  testWidgets(
    'summary chips interpolate both tones and fade through capacity changes',
    (tester) async {
      final controller = await _controller();
      final settings = controller.settings;
      Future<void> show() => tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SingleChildScrollView(
              child: ReadinessCard(controller: controller),
            ),
          ),
        ),
      );
      final capacity = find.byKey(
        const ValueKey('readiness-chip-discCapacity'),
      );
      Color fill() => tester
          .widget<Material>(
            find.ancestor(of: capacity, matching: find.byType(Material)).first,
          )
          .color!;
      Color ink() => tester
          .widget<Text>(
            find.descendant(of: capacity, matching: find.byType(Text)),
          )
          .style!
          .color!;
      await show();
      await tester.pumpAndSettle();
      final oldFill = fill();
      final oldInk = ink();
      settings
        ..source = 'src'
        ..sourceTreeUri = 'content://source'
        ..finalDir = 'out'
        ..finalTreeUri = 'content://target';
      await show();
      expect(fill(), oldFill);
      expect(ink(), oldInk);
      await tester.pump(const Duration(milliseconds: 24));
      final midFill = fill();
      final midInk = ink();
      await tester.pumpAndSettle();
      final fraction = SpringCurve.defaultEffects.transform(
        24000 / SpringCurve.defaultEffects.duration.inMicroseconds,
      );
      expect(
        midFill.toARGB32(),
        Color.lerp(oldFill, fill(), fraction)!.toARGB32(),
      );
      expect(
        midInk.toARGB32(),
        Color.lerp(oldInk, ink(), fraction)!.toARGB32(),
      );
      settings.capacity = 1;
      await show();
      await tester.pump(const Duration(milliseconds: 40));
      final outgoing = find
          .ancestor(of: find.text('DVD5'), matching: find.byType(Opacity))
          .first;
      expect(tester.widget<Opacity>(outgoing).opacity, inExclusiveRange(0, 1));
      await tester.pumpAndSettle();
      expect(find.text('DVD5'), findsNothing);
      expect(find.text('DVD9'), findsOneWidget);
    },
  );

  testWidgets(
    'advanced editor replaces its hint smoothly on phones and tablets',
    (tester) async {
      final controller = await _controller();
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetDevicePixelRatio);
      addTearDown(tester.view.resetPhysicalSize);
      for (final width in [390.0, 1120.0]) {
        tester.view.physicalSize = Size(width, 800);
        Future<void> show(bool advanced) async {
          controller.settings.advanced = advanced;
          await tester.pumpWidget(
            MaterialApp(
              home: Scaffold(
                body: SingleChildScrollView(
                  child: BasicsSection(controller: controller),
                ),
              ),
            ),
          );
        }

        await show(false);
        await tester.pumpAndSettle();
        final hint = find.text(strings.advancedHiddenHint);
        final swap = find
            .ancestor(of: hint, matching: find.byType(FadeThroughSwap))
            .first;
        final state = tester.state(swap);
        final start = tester.getSize(swap).height;
        await show(true);
        await tester.pump(const Duration(milliseconds: 40));
        expect(tester.state(swap), same(state));
        final middle = tester.getSize(swap).height;
        await tester.pumpAndSettle();
        expect(hint, findsNothing);
        final editor = find
            .ancestor(
              of: find.text(strings.sectionAdvanced),
              matching: find.byType(FadeThroughSwap),
            )
            .first;
        final end = tester.getSize(editor).height;
        expect(middle, inExclusiveRange(start, end));
      }
    },
  );

  testWidgets(
    'root follows platform remove-animations changes without a MediaQuery override',
    (tester) async {
      final controller = await _controller();
      final dispatcher = tester.binding.platformDispatcher;
      addTearDown(dispatcher.clearAccessibilityFeaturesTestValue);
      await tester.pumpWidget(DvdaMakerApp(controller: controller));
      await tester.pumpAndSettle();
      MaterialApp app() => tester.widget<MaterialApp>(find.byType(MaterialApp));
      expect(app().themeAnimationDuration, SpringCurve.slowEffects.duration);
      dispatcher.accessibilityFeaturesTestValue =
          const FakeAccessibilityFeatures(disableAnimations: true);
      await tester.pump();
      expect(app().themeAnimationDuration, Duration.zero);
      expect(
        app().theme!.filledButtonTheme.style!.animationDuration,
        Duration.zero,
      );
      expect(
        app().darkTheme!.filledButtonTheme.style!.animationDuration,
        Duration.zero,
      );
      expect(
        app().theme!.iconButtonTheme.style!.animationDuration,
        Duration.zero,
      );
      expect(
        app().darkTheme!.iconButtonTheme.style!.animationDuration,
        Duration.zero,
      );
      controller.setTheme('dark');
      await tester.pump();
      final context = tester.element(find.byType(ReadinessCard));
      expect(
        Theme.of(context).colorScheme.surface,
        app().darkTheme!.colorScheme.surface,
      );
      final header = find.descendant(
        of: find.byType(PageHeader),
        matching: find.byType(Material),
      );
      expect(
        tester.widget<Material>(header.first).animationDuration,
        Duration.zero,
      );
      dispatcher.clearAccessibilityFeaturesTestValue();
      await tester.pump();
      expect(app().themeAnimationDuration, SpringCurve.slowEffects.duration);
      expect(
        app().theme!.filledButtonTheme.style!.animationDuration,
        AppTheme.buttonMorphDuration,
      );
      expect(
        app().theme!.iconButtonTheme.style!.animationDuration,
        AppTheme.buttonMorphDuration,
      );
      await tester.pumpAndSettle();
    },
  );

  testWidgets(
    'theme uses a single slow effects clock and follows reduced motion',
    (tester) async {
      final controller = await _controller();
      Future<void> show(bool reduced) => tester.pumpWidget(
        MediaQuery(
          data: MediaQueryData(disableAnimations: reduced),
          child: DvdaMakerApp(controller: controller),
        ),
      );
      await show(false);
      await tester.pumpAndSettle();
      final app = tester.widget<MaterialApp>(find.byType(MaterialApp));
      expect(app.themeAnimationCurve, SpringCurve.slowEffects);
      expect(app.themeAnimationDuration, SpringCurve.slowEffects.duration);
      final icon = find
          .descendant(
            of: find.byType(ReadinessCard),
            matching: find.byType(AnimatedTones),
          )
          .first;
      Color iconFill() => tester
          .widget<ColoredBox>(
            find.descendant(of: icon, matching: find.byType(ColoredBox)).first,
          )
          .color;
      final first = iconFill();
      controller.setTheme('dark');
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 60));
      expect(iconFill(), isNot(first));
      expect(iconFill(), tester.widget<AnimatedTones>(icon).background);
      await tester.pumpAndSettle();
      await show(true);
      expect(
        tester
            .widget<MaterialApp>(find.byType(MaterialApp))
            .themeAnimationDuration,
        Duration.zero,
      );
      controller.setTheme('light');
      await tester.pumpAndSettle();
      expect(iconFill(), first);
    },
  );

  testWidgets(
    'update host interpolates tonal backdrop across the 600dp breakpoint',
    (tester) async {
      tester.view.devicePixelRatio = 1;
      tester.view.physicalSize = const Size(393, 720);
      addTearDown(tester.view.resetDevicePixelRatio);
      addTearDown(tester.view.resetPhysicalSize);
      final service = _Updates();
      addTearDown(service.dispose);
      const bodyKey = ValueKey('host-body');
      await tester.pumpWidget(
        MaterialApp(
          theme: AppTheme.light(),
          home: UpdateHost(
            service: service,
            strings: strings,
            child: const SizedBox.expand(key: bodyKey),
          ),
        ),
      );
      await tester.pumpAndSettle();
      final host = find.byType(UpdateHost);
      final scheme = Theme.of(tester.element(host)).colorScheme;
      final backdrop = find
          .descendant(of: host, matching: find.byType(ColoredBox))
          .first;
      Color fill() => tester.widget<ColoredBox>(backdrop).color;
      final body = tester.element(find.byKey(bodyKey));
      expect(fill(), scheme.surfaceContainer);

      tester.view.physicalSize = const Size(800, 720);
      await tester.pump();
      expect(fill(), scheme.surfaceContainer);
      expect(tester.element(find.byKey(bodyKey)), same(body));
      await tester.pump(const Duration(milliseconds: 24));
      expect(fill(), isNot(scheme.surfaceContainer));
      expect(fill(), isNot(scheme.surfaceContainerHigh));
      await tester.pumpAndSettle();
      expect(fill(), scheme.surfaceContainerHigh);
      expect(tester.element(find.byKey(bodyKey)), same(body));
    },
  );

  testWidgets(
    'ReadinessCard skips mount bounce and AudioSection transitions encoding cards smoothly across 700dp',
    (tester) async {
      tester.view.devicePixelRatio = 1;
      tester.view.physicalSize = const Size(400, 720);
      addTearDown(tester.view.resetDevicePixelRatio);
      addTearDown(tester.view.resetPhysicalSize);
      final controller = await _controller();
      controller.settings.audioMode = 'mlp-batch';

      Widget readinessHost() => MaterialApp(
        theme: AppTheme.light(),
        home: Scaffold(
          body: SingleChildScrollView(
            child: ReadinessCard(controller: controller),
          ),
        ),
      );
      await tester.pumpWidget(readinessHost());
      final readinessShape = find.descendant(
        of: find.byType(ReadinessCard),
        matching: find.byType(ShapeIcon),
      );
      double scaleOf(Finder target) => tester
          .widget<Transform>(
            find.ancestor(of: target, matching: find.byType(Transform)).first,
          )
          .transform
          .entry(0, 0);
      expect(scaleOf(readinessShape), closeTo(1.0, 1e-6));
      await tester.pumpAndSettle();

      controller.settings
        ..source = 'src'
        ..sourceTreeUri = 'content://source'
        ..finalDir = 'out'
        ..finalTreeUri = 'content://target';
      await tester.pumpWidget(readinessHost());
      expect(scaleOf(readinessShape), closeTo(0.7, 1e-6));
      await tester.pumpAndSettle();
      expect(scaleOf(readinessShape), closeTo(1.0, 1e-6));

      await tester.pumpWidget(
        MaterialApp(
          theme: AppTheme.light(),
          home: Scaffold(
            body: SingleChildScrollView(
              child: AudioSection(
                controller: controller,
                focusTarget: AudioFocusTarget.audioMode,
                focusToken: 1,
              ),
            ),
          ),
        ),
      );
      final lpcmShape = find.descendant(
        of: find.byKey(const ValueKey('mode-lpcm')),
        matching: find.byType(ShapeIcon),
      );
      expect(scaleOf(lpcmShape), closeTo(1.0, 1e-6));
      await tester.pumpAndSettle();

      final group = find
          .descendant(
            of: find.byType(AudioSection),
            matching: find.byType(FadeThroughSwap),
          )
          .first;
      final narrowHeight = tester.getSize(group).height;

      tester.view.physicalSize = const Size(800, 720);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 48));
      final midHeight = tester.getSize(group).height;
      await tester.pumpAndSettle();
      final wideHeight = tester.getSize(group).height;
      expect(wideHeight, lessThan(narrowHeight));
      expect(midHeight, inExclusiveRange(wideHeight, narrowHeight));
      final mlpCard = tester.widget<ChoiceCard>(
        find.byKey(const ValueKey('mode-mlp-batch')),
      );
      expect(mlpCard.highlightPulse, 0);

      tester.view.physicalSize = const Size(320, 720);
      await tester.pump();
      for (var i = 0; i < 25; i++) {
        await tester.pump(const Duration(milliseconds: 16));
        expect(tester.takeException(), isNull);
      }
      await tester.pumpAndSettle();
      expect(tester.getSize(group).height, greaterThan(wideHeight));
    },
  );
}
