import 'dart:ui' show SemanticsAction;

import 'package:dvda_maker/src/models/app_settings.dart';
import 'package:dvda_maker/src/models/profile_catalog.dart';
import 'package:dvda_maker/src/services/app_controller.dart';
import 'package:dvda_maker/src/services/platform_service.dart';
import 'package:dvda_maker/src/services/settings_store.dart';
import 'package:dvda_maker/src/ui/home_screen.dart';
import 'package:dvda_maker/src/ui/widgets/expressive.dart';
import 'package:dvda_maker/src/ui/widgets/expressive_navigation.dart';
import 'package:dvda_maker/src/ui/widgets/motion.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'gui_behavior_test.dart' show FakeRunningController;
import 'profile_catalog_fixture.dart';

class _Controller extends FakeRunningController {
  _Controller(SettingsStore store)
    : super(
        settings: AppSettings()..language = 'en',
        store: store,
        platform: PlatformService(),
      );

  @override
  TaskPhase get phase => running ? TaskPhase.running : TaskPhase.failure;

  @override
  int problemCount = 0;
}

Future<_Controller> _home(WidgetTester tester, double width) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = Size(width, 720);
  addTearDown(tester.view.resetDevicePixelRatio);
  addTearDown(tester.view.resetPhysicalSize);
  SharedPreferences.setMockInitialValues(<String, Object>{});
  final controller = _Controller(await SettingsStore.open());
  addTearDown(controller.dispose);
  await tester.pumpWidget(
    MaterialApp(home: HomeScreen(controller: controller)),
  );
  await tester.pumpAndSettle();
  return controller;
}

void main() {
  setUpAll(() => ProfileCatalog.install(testCatalog()));

  testWidgets('toolbar fill, label and icon transition on the same frame', (
    tester,
  ) async {
    Future<void> show(bool selected) => tester.pumpWidget(
      MaterialApp(
        home: Center(
          child: ExpressiveFloatingToolbar(
            actions: [
              ExpressiveToolbarAction(
                icon: Icons.filter_list,
                label: 'Filter',
                showLabel: true,
                selected: selected,
                onPressed: () {},
              ),
            ],
          ),
        ),
      ),
    );
    final icon = find.byIcon(Icons.filter_list);
    final text = find.text('Filter');
    Color ink() => IconTheme.of(tester.element(icon)).color!;
    Color label() => DefaultTextStyle.of(tester.element(text)).style.color!;
    Color fill() => tester
        .widget<Material>(
          find.ancestor(of: icon, matching: find.byType(Material)).first,
        )
        .color!;

    await show(false);
    final unselected = ink();
    expect(label(), unselected);
    await show(true);
    expect(ink(), unselected);
    await tester.pump(const Duration(milliseconds: 36));
    final midInk = ink();
    final amount = fill().a;
    expect(amount, inExclusiveRange(0.0, 1.0));
    expect(midInk, label());
    await tester.pumpAndSettle();
    expect(fill().a, 1);
    expect(midInk, Color.lerp(unselected, ink(), amount));
    expect(label(), ink());
  });

  testWidgets(
    'navigation fades when disabled and loses tap permission immediately',
    (tester) async {
      Future<void> show(bool selected) => tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            bottomNavigationBar: ExpressiveNavigationBar(
              selectedIndex: selected ? 1 : 0,
              onSelected: (_) {},
              destinations: [
                ExpressiveDestination(
                  icon: Icons.album,
                  selectedIcon: Icons.album,
                  label: 'Setup',
                  enabled: !selected,
                ),
                const ExpressiveDestination(
                  icon: Icons.audiotrack,
                  selectedIcon: Icons.audiotrack,
                  label: 'Audio',
                ),
              ],
            ),
          ),
        ),
      );
      final setup = find.text('Setup');
      final fade = find
          .ancestor(of: setup, matching: find.byType(FadeTransition))
          .first;
      double opacity() => tester.widget<FadeTransition>(fade).opacity.value;
      Color ink() =>
          IconTheme.of(tester.element(find.byIcon(Icons.audiotrack))).color!;
      await show(false);
      await tester.pumpAndSettle();
      final start = ink();
      await show(true);
      expect(ink(), start);
      expect(opacity(), 1);
      expect(
        find.semantics
            .byLabel('Setup')
            .evaluate()
            .single
            .getSemanticsData()
            .hasAction(SemanticsAction.tap),
        isFalse,
      );
      await tester.pump(const Duration(milliseconds: 32));
      final mid = ink();
      expect(mid, isNot(start));
      expect(opacity(), inExclusiveRange(0.38, 1.0));
      await tester.pumpAndSettle();
      expect(opacity(), 0.38);
      expect(mid, isNot(ink()));
    },
  );

  testWidgets('large toolbar labels leave room for all icon buttons', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: MediaQuery(
          data: MediaQueryData(textScaler: TextScaler.linear(2)),
          child: Center(
            child: SizedBox(
              width: 296,
              child: ExpressiveFloatingToolbar(
                actions: [
                  ExpressiveToolbarAction(
                    icon: Icons.filter_list,
                    label: 'Only problems',
                    showLabel: true,
                    onPressed: () {},
                  ),
                  ExpressiveToolbarAction(
                    icon: Icons.copy,
                    label: 'Copy',
                    onPressed: () {},
                  ),
                  ExpressiveToolbarAction(
                    icon: Icons.download,
                    label: 'Download',
                    onPressed: () {},
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
    expect(find.semantics.byLabel('Only problems'), findsOneWidget);
    expect(find.byIcon(Icons.download).hitTestable(), findsOneWidget);
  });

  testWidgets('the rail and page surface interpolate across both breakpoints', (
    tester,
  ) async {
    final controller = await _home(tester, 599);
    controller.setUnfinishedProgress(true);
    await tester.pumpAndSettle();
    Future<void> resize(double width) async {
      tester.view.physicalSize = Size(width, 720);
      await tester.pump();
    }

    final rail = find.byType(ExpressiveNavigationRail);
    final surface = find
        .ancestor(
          of: find.byType(FadeThroughSwitcher),
          matching: find.byType(ClipRRect),
        )
        .first;
    double radius() => tester
        .widget<ClipRRect>(surface)
        .borderRadius
        .resolve(TextDirection.ltr)
        .topLeft
        .x;
    double width() => tester.getSize(rail).width;
    expect(radius(), 0);
    await resize(1199);
    await tester.pump(const Duration(milliseconds: 50));
    expect(radius(), inExclusiveRange(0.0, 28.0));
    expect(tester.getTopLeft(surface).dy, inExclusiveRange(0.0, 8.0));
    await tester.pumpAndSettle();
    expect(radius(), 28);
    expect(width(), 92);
    final tab = find.descendant(
      of: rail,
      matching: find.text(controller.strings.tabAudio),
    );
    final label = tester.element(tab);
    final fab = tester.state(find.byType(ExpressiveFab));
    await resize(1200);
    expect(width(), 92);
    await tester.pump(const Duration(milliseconds: 48));
    expect(width(), inExclusiveRange(92.0, 232.0));
    expect(tester.element(tab), same(label));
    expect(find.semantics.byLabel(controller.strings.tabAudio), findsOneWidget);
    await resize(1199);
    await tester.pump(const Duration(milliseconds: 32));
    await resize(1200);
    await tester.pumpAndSettle();
    expect(width(), 232);
    expect(tester.state(find.byType(ExpressiveFab)), same(fab));
    expect(tester.element(tab), same(label));
    await resize(1199);
    await tester.pumpAndSettle();
    expect(width(), 92);
    await resize(1200);
    await tester.pump(const Duration(milliseconds: 48));
    tester.binding.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(
      tester.binding.platformDispatcher.clearAccessibilityFeaturesTestValue,
    );
    await tester.pump();
    expect(width(), 232);
    await resize(1199);
    expect(width(), 92);
    await resize(599);
    expect(radius(), 0);
  });

  testWidgets(
    'rail caption follows the FAB and task badges change independently',
    (tester) async {
      final controller = await _home(tester, 800);
      final fab = find.byType(ExpressiveFab);
      final fade = find.descendant(of: fab, matching: find.byType(Opacity));
      final icon = find.descendant(
        of: fab,
        matching: find.byIcon(Icons.play_arrow_rounded),
      );
      final caption = find.descendant(
        of: fab,
        matching: find.text(controller.strings.actionBuild),
      );
      final spacing = tester.getCenter(caption).dy - tester.getCenter(icon).dy;
      final badge = find.descendant(
        of: find.byType(ExpressiveNavigationRail),
        matching: find.byType(Badge),
      );
      await controller.runAction('build');
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 64));
      expect(fade, findsOneWidget);
      final amount = tester.widget<Opacity>(fade).opacity;
      expect(amount, inExclusiveRange(0.0, 1.0));
      expect(
        tester.getCenter(caption).dy - tester.getCenter(icon).dy,
        closeTo(spacing * amount, 0.01),
      );
      final badgeFade = find
          .ancestor(of: badge, matching: find.byType(FadeTransition))
          .first;
      expect(
        tester.widget<FadeTransition>(badgeFade).opacity.value,
        inExclusiveRange(0.0, 1.0),
      );
      controller
        ..running = false
        ..problemCount = 3
        ..notify();
      await tester.pump();
      expect(badge, findsNWidgets(2));
      await tester.pumpAndSettle();
      expect(badge, findsOneWidget);
      expect(
        find.descendant(of: badge, matching: find.text('3')),
        findsOneWidget,
      );
      controller
        ..problemCount = 0
        ..notify();
      await tester.pumpAndSettle();
      expect(badge, findsNothing);
    },
  );

  testWidgets(
    'FAB switches busy glyph and label with a single visibility fade',
    (tester) async {
      Future<void> show(bool busy, {bool reduced = false}) => tester.pumpWidget(
        MaterialApp(
          home: MediaQuery(
            data: MediaQueryData(disableAnimations: reduced),
            child: Center(
              child: ExpressiveFab(
                onPressed: busy ? null : () {},
                label: busy ? 'Continue' : 'Build',
                icon: busy
                    ? const ExpressiveLoadingIndicator(size: 24)
                    : const Icon(Icons.play_arrow),
              ),
            ),
          ),
        ),
      );
      final fab = find.byType(ExpressiveFab);
      await show(false);
      await tester.pumpAndSettle();
      await show(true);
      await tester.pump(const Duration(milliseconds: 32));
      expect(
        find.descendant(of: fab, matching: find.byType(Opacity)),
        findsOneWidget,
      );
      for (final child in [
        find.byType(ExpressiveLoadingIndicator),
        find.text('Continue'),
      ]) {
        final fade = find
            .ancestor(of: child, matching: find.byType(FadeTransition))
            .first;
        expect(
          tester.widget<FadeTransition>(fade).opacity.value,
          inExclusiveRange(0.0, 1.0),
        );
      }
      await show(false, reduced: true);
      await tester.pump();
      expect(find.byType(ExpressiveLoadingIndicator), findsNothing);
      expect(find.text('Continue'), findsNothing);
      expect(find.text('Build'), findsOneWidget);
    },
  );
}
