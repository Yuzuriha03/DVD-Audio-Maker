import 'dart:ui' show SemanticsAction;

import 'package:dvda_maker/src/models/app_settings.dart';
import 'package:dvda_maker/src/models/profile_catalog.dart';
import 'package:dvda_maker/src/services/app_controller.dart';
import 'package:dvda_maker/src/services/platform_service.dart';
import 'package:dvda_maker/src/services/settings_store.dart';
import 'package:dvda_maker/src/ui/home_screen.dart';
import 'package:dvda_maker/src/ui/widgets/expressive.dart';
import 'package:dvda_maker/src/ui/widgets/expressive_navigation.dart';
import 'package:dvda_maker/src/ui/widgets/log_panel.dart';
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
    int weight() =>
        DefaultTextStyle.of(tester.element(text)).style.fontWeight!.value;
    Color fill() => tester
        .widget<Material>(
          find.ancestor(of: icon, matching: find.byType(Material)).first,
        )
        .color!;

    await show(false);
    final unselected = ink();
    expect(label(), unselected);
    expect(weight(), 600);
    await show(true);
    expect(ink(), unselected);
    expect(weight(), 600);
    await tester.pump(const Duration(milliseconds: 36));
    final midInk = ink();
    final amount = fill().a;
    expect(amount, inExclusiveRange(0.0, 1.0));
    expect(midInk, label());
    expect(weight(), inExclusiveRange(600, 700));
    await tester.pumpAndSettle();
    expect(weight(), 700);
    expect(fill().a, 1);
    expect(midInk, Color.lerp(unselected, ink(), amount));
    expect(label(), ink());
  });

  testWidgets('filter selection changes glyphs in the full screen log', (
    tester,
  ) async {
    final controller = await _home(tester, 393);
    await tester.pumpWidget(
      MaterialApp(home: LogViewerPage(controller: controller)),
    );
    await tester.pumpAndSettle();
    final normal = find.byIcon(Icons.filter_list_rounded);
    final selected = find.byIcon(Icons.check_rounded);
    expect(normal, findsOneWidget);
    await tester.tap(normal);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 32));
    final fade = find
        .ancestor(of: selected, matching: find.byType(FadeTransition))
        .first;
    expect(
      tester.widget<FadeTransition>(fade).opacity.value,
      inExclusiveRange(0, 1),
    );
    await tester.pumpAndSettle();
    expect(selected, findsOneWidget);
    expect(normal, findsNothing);
    await tester.tap(selected);
    await tester.pumpAndSettle();
    expect(normal, findsOneWidget);
    expect(selected, findsNothing);
  });

  testWidgets('each destination bounces only once, on selection', (
    tester,
  ) async {
    Future<void> show(int index) => tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          bottomNavigationBar: ExpressiveNavigationBar(
            selectedIndex: index,
            onSelected: (_) {},
            destinations: const [
              ExpressiveDestination(
                icon: Icons.album_outlined,
                selectedIcon: Icons.album,
                label: 'Setup',
              ),
              ExpressiveDestination(
                icon: Icons.audiotrack,
                selectedIcon: Icons.audiotrack,
                label: 'Audio',
              ),
            ],
          ),
        ),
      ),
    );
    double width(IconData data) {
      final icon = find.byIcon(data);
      return tester.getTopRight(icon).dx - tester.getTopLeft(icon).dx;
    }

    await show(0);
    await tester.pumpAndSettle();
    await show(1);
    expect(width(Icons.album_outlined), closeTo(24, 0.001));
    final initial = width(Icons.audiotrack);
    expect(initial, closeTo(24 * 0.7, 0.001));
    await tester.pump(const Duration(milliseconds: 36));
    final mid = width(Icons.audiotrack);
    expect(mid, greaterThan(initial));
    expect(width(Icons.album_outlined), closeTo(24, 0.001));
    await tester.pumpAndSettle();
    await show(0);
    expect(width(Icons.audiotrack), closeTo(24, 0.001));
    expect(width(Icons.album), closeTo(initial, 0.001));
    await tester.pump(const Duration(milliseconds: 36));
    expect(width(Icons.album), closeTo(mid, 0.001));
    expect(width(Icons.audiotrack), closeTo(24, 0.001));
    await tester.pumpAndSettle();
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
    'FAB captions swap sequentially and busy controls share disabled colors',
    (tester) async {
      for (final rail in [false, true]) {
        Future<void> show(bool busy, {bool reduced = false}) =>
            tester.pumpWidget(
              MaterialApp(
                home: MediaQuery(
                  data: MediaQueryData(disableAnimations: reduced),
                  child: Center(
                    child: SizedBox(
                      width: rail ? 68 : 200,
                      child: ExpressiveFab(
                        key: ValueKey(rail),
                        rail: rail,
                        extended: !rail,
                        onPressed: busy ? null : () {},
                        label: busy ? 'Continue' : 'Build',
                        icon: busy
                            ? const ExpressiveLoadingIndicator(size: 24)
                            : const Icon(Icons.play_arrow),
                        splitMenuItems: [
                          if (busy)
                            ExpressiveSplitMenuItem(
                              label: 'Restart',
                              onSelected: () {},
                            ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
            );
        final fab = find.byType(ExpressiveFab);
        final visibility = find.descendant(
          of: fab,
          matching: find.byType(Opacity),
        );
        final spinner = find.byType(ExpressiveLoadingIndicator);
        final primary = find
            .ancestor(of: spinner, matching: find.byType(Material))
            .first;
        Color spinnerColor() =>
            (tester
                        .widget<DecoratedBox>(
                          find.descendant(
                            of: spinner,
                            matching: find.byType(DecoratedBox),
                          ),
                        )
                        .decoration
                    as ShapeDecoration)
                .color!;
        double alpha(String label) {
          final text = find.text(label);
          if (text.evaluate().isEmpty) return 0;
          final fade = find
              .ancestor(of: text, matching: find.byType(FadeTransition))
              .first;
          return tester.widget<FadeTransition>(fade).opacity.value;
        }

        await show(false);
        await tester.pumpAndSettle();
        final scheme = Theme.of(tester.element(fab)).colorScheme;
        await show(true);
        expect(visibility, findsOneWidget);
        expect(tester.widget<Material>(primary).color, scheme.primary);
        expect(spinnerColor(), scheme.onPrimary);
        final next = find.semantics.byLabel('Continue').evaluate().single;
        expect(next.getSemanticsData().hasAction(SemanticsAction.tap), isFalse);
        var sawExit = false;
        var sawEntry = false;
        for (var frame = 0; frame < 28; frame++) {
          await tester.pump(const Duration(milliseconds: 16));
          final old = alpha('Build');
          final incoming = alpha('Continue');
          expect(old * incoming, 0, reason: 'frame $frame, rail=$rail');
          sawExit |= old > 0 && old < 1;
          sawEntry |= incoming > 0 && incoming < 1;
          if (frame == 1) {
            final fade = find
                .ancestor(of: spinner, matching: find.byType(FadeTransition))
                .first;
            expect(
              tester.widget<FadeTransition>(fade).opacity.value,
              inExclusiveRange(0.0, 1.0),
            );
            expect(
              tester.widget<Material>(primary).color!.a,
              inExclusiveRange(31 / 255, 1),
            );
            expect(spinnerColor(), isNot(scheme.primary));
            expect(spinnerColor(), isNot(scheme.onPrimary));
          }
        }
        expect(sawExit && sawEntry, isTrue);
        expect(alpha('Continue'), 1);
        expect(
          tester.widget<Material>(primary).color,
          scheme.onSurface.withAlpha(31),
        );
        final foreground = scheme.onSurface.withAlpha(97);
        expect(spinnerColor(), foreground);
        expect(
          DefaultTextStyle.of(tester.element(find.text('Continue')))
              .style
              .color,
          foreground,
        );
        if (!rail) {
          final arrow = find.byIcon(Icons.keyboard_arrow_down_rounded);
          final secondary = find
              .ancestor(of: arrow, matching: find.byType(Material))
              .first;
          expect(
            tester.widget<Material>(secondary).color,
            scheme.onSurface.withAlpha(31),
          );
          expect(tester.widget<Icon>(arrow).color, foreground);
        }
        await show(false, reduced: true);
        await tester.pump();
        expect(spinner, findsNothing);
        expect(find.text('Continue'), findsNothing);
        expect(find.text('Build'), findsOneWidget);
        expect(visibility, findsOneWidget);
      }
    },
  );

  testWidgets('old action labels retain their width until the exit ends', (
    tester,
  ) async {
    for (final fab in [false, true]) {
      Future<void> show(String label) => tester.pumpWidget(
        MaterialApp(
          home: Center(
            child: fab
                ? ExpressiveFab(
                    icon: const Icon(Icons.play_arrow),
                    label: label,
                    onPressed: () {},
                  )
                : ExpressiveFloatingToolbar(
                    actions: [
                      ExpressiveToolbarAction(
                        icon: Icons.filter_list,
                        label: label,
                        showLabel: true,
                        onPressed: () {},
                      ),
                    ],
                  ),
          ),
        ),
      );
      final old = find.text('Continue');
      final next = find.text('Go');
      await show('Continue');
      await tester.pumpAndSettle();
      final fullWidth = tester.getSize(old).width;
      await show('Go');
      expect(find.semantics.byLabel('Go'), findsOneWidget);
      var sawExit = false;
      var sawEntry = false;
      for (var frame = 0; frame < 25; frame++) {
        await tester.pump(const Duration(milliseconds: 16));
        if (old.evaluate().isNotEmpty) {
          expect(tester.getSize(old).width, fullWidth);
          expect(next, findsNothing);
          sawExit = true;
        } else {
          expect(next, findsOneWidget);
          sawEntry = true;
        }
      }
      expect(sawExit && sawEntry, isTrue);
      await tester.pumpAndSettle();
    }
  });

  testWidgets(
    'disabling or hiding pressed actions releases their shape and scale',
    (tester) async {
      Future<void> show({bool enabled = true, bool visible = true}) {
        final onPressed = enabled ? () {} : null;
        return tester.pumpWidget(
          MaterialApp(
            home: Scaffold(
              body: Center(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    ExpressiveFab(
                      icon: const Icon(Icons.play_arrow),
                      label: 'Start',
                      onPressed: onPressed,
                      visible: visible,
                      splitMenuItems: [
                        ExpressiveSplitMenuItem(
                          label: 'Restart',
                          onSelected: () {},
                        ),
                      ],
                    ),
                    ExpressiveFloatingToolbar(
                      actions: [
                        ExpressiveToolbarAction(
                          icon: Icons.copy,
                          label: 'Copy',
                          onPressed: onPressed,
                        ),
                      ],
                    ),
                  ],
                ),
              ),
            ),
          ),
        );
      }

      await show();
      for (final glyph in [
        Icons.play_arrow,
        Icons.keyboard_arrow_down_rounded,
        Icons.copy,
      ]) {
        final icon = find.byIcon(glyph);
        final surface = find
            .ancestor(of: icon, matching: find.byType(Material))
            .first;
        final transform = find
            .ancestor(of: surface, matching: find.byType(Transform))
            .first;
        double scale() =>
            tester.widget<Transform>(transform).transform.entry(0, 0);
        final restingShape = tester.widget<Material>(surface).shape;
        final gesture = await tester.startGesture(tester.getCenter(icon));
        await tester.pump(const Duration(milliseconds: 120));
        await tester.pump(const Duration(milliseconds: 40));
        expect(scale(), lessThan(1));
        final hide = glyph == Icons.keyboard_arrow_down_rounded;
        await show(enabled: hide, visible: !hide);
        await tester.pump(const Duration(milliseconds: 750));
        expect(scale(), 1);
        expect(tester.widget<Material>(surface).shape, restingShape);
        await gesture.cancel();
        await show();
        await tester.pumpAndSettle();
        expect(scale(), 1);
      }
      await tester.tap(find.byIcon(Icons.keyboard_arrow_down_rounded));
      await tester.pumpAndSettle();
      expect(find.text('Restart'), findsOneWidget);
      await show(enabled: false);
      await tester.pumpAndSettle();
      expect(find.text('Restart'), findsNothing);
    },
  );

  testWidgets(
    'split FAB closes menu and resets chevron cleanly when split collapses',
    (tester) async {
      Widget fabHost({
        required bool split,
        bool reduced = false,
        bool active = true,
      }) => MaterialApp(
        home: MediaQuery(
          data: MediaQueryData(disableAnimations: reduced),
          child: Scaffold(
            body: Center(
              child: ExpressiveFab(
                icon: const Icon(Icons.play_arrow),
                label: 'Continue',
                onPressed: () {},
                active: active,
                splitMenuItems: split
                    ? [
                        ExpressiveSplitMenuItem(
                          label: 'Restart',
                          onSelected: () {},
                        ),
                      ]
                    : const <ExpressiveSplitMenuItem>[],
              ),
            ),
          ),
        ),
      );
      final arrow = find.byIcon(Icons.keyboard_arrow_down_rounded);
      final splitMaterial = find
          .ancestor(of: arrow, matching: find.byType(Material))
          .first;
      double cosAngle() => tester
          .widget<Transform>(
            find.ancestor(of: arrow, matching: find.byType(Transform)).first,
          )
          .transform
          .entry(0, 0);

      await tester.pumpWidget(fabHost(split: true));
      await tester.pumpAndSettle();
      final restingShape = tester.widget<Material>(splitMaterial).shape;
      expect(cosAngle(), closeTo(1.0, 1e-6));

      await tester.tap(arrow);
      await tester.pumpAndSettle();
      expect(find.text('Restart'), findsOneWidget);
      expect(cosAngle(), closeTo(-1.0, 1e-6));

      await tester.pumpWidget(fabHost(split: false, reduced: true));
      await tester.pump();
      expect(find.text('Restart'), findsNothing);

      await tester.pumpWidget(fabHost(split: true, reduced: true));
      await tester.pump();
      expect(find.text('Restart'), findsNothing);
      expect(cosAngle(), closeTo(1.0, 1e-6));
      expect(tester.widget<Material>(splitMaterial).shape, restingShape);

      await tester.pumpWidget(fabHost(split: true));
      await tester.pumpAndSettle();
      await tester.tap(arrow);
      await tester.pumpAndSettle();
      expect(find.text('Restart'), findsOneWidget);

      await tester.pumpWidget(fabHost(split: false));
      await tester.pumpAndSettle();
      await tester.pumpWidget(fabHost(split: true));
      await tester.pumpAndSettle();
      expect(find.text('Restart'), findsNothing);
      expect(cosAngle(), closeTo(1.0, 1e-6));
      expect(tester.widget<Material>(splitMaterial).shape, restingShape);

      await tester.tap(arrow);
      await tester.pumpAndSettle();
      expect(find.text('Restart'), findsOneWidget);
      expect(cosAngle(), closeTo(-1.0, 1e-6));

      final scheme = Theme.of(tester.element(arrow)).colorScheme;
      final primary = find
          .descendant(
            of: find.byType(ExpressiveFab),
            matching: find.byType(Material),
          )
          .first;
      await tester.pumpWidget(fabHost(split: true, active: false));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 24));
      expect(tester.widget<Material>(primary).color, scheme.primary);
      expect(find.text('Restart').hitTestable(), findsNothing);
      expect(cosAngle(), greaterThan(-1.0));
      await tester.pumpAndSettle();
      expect(find.text('Restart'), findsNothing);
      expect(cosAngle(), closeTo(1.0, 1e-6));
      expect(tester.widget<Material>(splitMaterial).shape, restingShape);

      await tester.pumpWidget(fabHost(split: true, active: true));
      await tester.pumpAndSettle();
      await tester.tap(arrow);
      await tester.pumpAndSettle();
      expect(find.text('Restart'), findsOneWidget);
    },
  );

  testWidgets(
    'split FAB menu animates open, reverses cleanly on mid-close reopen, and snaps in reduced motion',
    (tester) async {
      Widget fabHost({bool reduced = false}) => MaterialApp(
        home: MediaQuery(
          data: MediaQueryData(disableAnimations: reduced),
          child: Scaffold(
            body: Center(
              child: ExpressiveFab(
                icon: const Icon(Icons.play_arrow),
                label: 'Continue',
                onPressed: () {},
                splitMenuItems: [
                  ExpressiveSplitMenuItem(label: 'Restart', onSelected: () {}),
                ],
              ),
            ),
          ),
        ),
      );
      final arrow = find.byIcon(Icons.keyboard_arrow_down_rounded);
      double cosAngle() => tester
          .widget<Transform>(
            find.ancestor(of: arrow, matching: find.byType(Transform)).first,
          )
          .transform
          .entry(0, 0);

      await tester.pumpWidget(fabHost());
      await tester.pumpAndSettle();
      await tester.tap(arrow);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 40));
      final menuFade = find
          .ancestor(
            of: find.text('Restart'),
            matching: find.byType(FadeTransition),
          )
          .first;
      expect(
        tester.widget<FadeTransition>(menuFade).opacity.value,
        inExclusiveRange(0.0, 1.0),
      );
      await tester.pumpAndSettle();
      expect(find.text('Restart'), findsOneWidget);
      expect(cosAngle(), closeTo(-1.0, 1e-6));

      await tester.tap(arrow);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 32));
      expect(cosAngle(), inExclusiveRange(-1.0, 1.0));
      expect(find.text('Restart').hitTestable(), findsNothing);

      await tester.tap(arrow);
      await tester.pumpAndSettle();
      expect(find.text('Restart'), findsOneWidget);
      expect(cosAngle(), closeTo(-1.0, 1e-6));

      await tester.pumpWidget(fabHost(reduced: true));
      await tester.pump();
      await tester.tap(arrow);
      await tester.pump();
      expect(find.text('Restart'), findsNothing);

      await tester.tap(arrow);
      await tester.pump();
      expect(find.text('Restart'), findsOneWidget);
      expect(
        tester
            .widget<FadeTransition>(
              find
                  .ancestor(
                    of: find.text('Restart'),
                    matching: find.byType(FadeTransition),
                  )
                  .first,
            )
            .opacity
            .value,
        1.0,
      );
    },
  );

  testWidgets(
    'FAB press animates elevation smoothly instead of snapping in one frame',
    (tester) async {
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Center(
              child: ExpressiveFab(
                icon: const Icon(Icons.play_arrow),
                label: 'Build',
                onPressed: () {},
                splitMenuItems: [
                  ExpressiveSplitMenuItem(label: 'Restart', onSelected: () {}),
                ],
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      for (final iconData in [
        Icons.play_arrow,
        Icons.keyboard_arrow_down_rounded,
      ]) {
        final icon = find.byIcon(iconData);
        final surface = find
            .ancestor(of: icon, matching: find.byType(Material))
            .first;
        double elevation() => tester.widget<Material>(surface).elevation;
        expect(elevation(), closeTo(3.0, 1e-6));

        final press = await tester.startGesture(tester.getCenter(icon));
        await tester.pump();
        expect(elevation(), closeTo(3.0, 1e-6));
        await tester.pump(const Duration(milliseconds: 32));
        expect(elevation(), inExclusiveRange(1.0, 3.0));
        await tester.pumpAndSettle();
        expect(elevation(), closeTo(1.0, 1e-6));

        await press.up();
        await tester.pump();
        await tester.pump(const Duration(milliseconds: 32));
        expect(elevation(), inExclusiveRange(1.0, 3.0));
        await tester.pumpAndSettle();
        expect(elevation(), closeTo(3.0, 1e-6));
      }
    },
  );

  testWidgets(
    'nav items skip mount bounce, stay smooth on mid-bounce Audio switch, and overshoot in extended rail',
    (tester) async {
      const destinations = [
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
      ];
      Widget barHost(int selected) => MaterialApp(
        home: Scaffold(
          bottomNavigationBar: ExpressiveNavigationBar(
            selectedIndex: selected,
            onSelected: (_) {},
            destinations: destinations,
          ),
        ),
      );
      double iconWidth(IconData data) {
        final icon = find.byIcon(data);
        return tester.getTopRight(icon).dx - tester.getTopLeft(icon).dx;
      }

      await tester.pumpWidget(barHost(0));
      expect(iconWidth(Icons.album), closeTo(24, 0.001));
      await tester.pumpAndSettle();

      await tester.pumpWidget(barHost(1));
      expect(iconWidth(Icons.graphic_eq_rounded), closeTo(24 * 0.7, 0.001));
      await tester.pump(const Duration(milliseconds: 36));
      final midWidth = iconWidth(Icons.graphic_eq_rounded);
      expect(midWidth, inExclusiveRange(24 * 0.7, 24.0));

      await tester.pumpWidget(barHost(0));
      await tester.pump();
      expect(iconWidth(Icons.graphic_eq_rounded), closeTo(midWidth, 0.001));
      await tester.pumpAndSettle();

      Widget railHost(int selected) => MaterialApp(
        home: Scaffold(
          body: SizedBox(
            height: 400,
            child: ExpressiveNavigationRail(
              selectedIndex: selected,
              extended: true,
              onSelected: (_) {},
              destinations: destinations,
            ),
          ),
        ),
      );

      await tester.pumpWidget(railHost(0));
      await tester.pumpAndSettle();
      final audioInk = find.byType(InkResponse).at(1);
      double indicatorWidth() => tester
          .getSize(
            find
                .descendant(
                  of: audioInk,
                  matching: find.byWidgetPredicate(
                    (w) =>
                        w is Container &&
                        w.decoration is ShapeDecoration &&
                        (w.decoration! as ShapeDecoration).shape
                            is StadiumBorder,
                  ),
                )
                .first,
          )
          .width;

      await tester.pumpWidget(railHost(1));
      var maxWidth = 0.0;
      for (var frame = 0; frame < 20; frame++) {
        await tester.pump(const Duration(milliseconds: 16));
        final w = indicatorWidth();
        if (w > maxWidth) maxWidth = w;
      }
      await tester.pumpAndSettle();
      final restingWidth = indicatorWidth();
      expect(restingWidth, closeTo(208, 0.1));
      expect(maxWidth, greaterThan(restingWidth + 5));
    },
  );
}
