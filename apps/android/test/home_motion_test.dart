import 'dart:async';

import 'package:dvda_maker/bridge.dart';
import 'package:dvda_maker/src/models/app_settings.dart';
import 'package:dvda_maker/src/models/profile_catalog.dart';
import 'package:dvda_maker/src/services/platform_service.dart';
import 'package:dvda_maker/src/services/settings_store.dart';
import 'package:dvda_maker/src/ui/author_credits_page.dart';
import 'package:dvda_maker/src/ui/home_screen.dart';
import 'package:dvda_maker/src/ui/sections/basics_section.dart';
import 'package:dvda_maker/src/ui/sections/task_section.dart';
import 'package:dvda_maker/src/ui/widgets/common.dart';
import 'package:dvda_maker/src/ui/widgets/expressive_navigation.dart';
import 'package:dvda_maker/src/ui/widgets/motion.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'gui_behavior_test.dart' show FakeRunningController;
import 'profile_catalog_fixture.dart';

Future<FakeRunningController> _controller(
  WidgetTester tester,
  double width,
) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = Size(width, 720);
  addTearDown(tester.view.resetPhysicalSize);
  addTearDown(tester.view.resetDevicePixelRatio);
  SharedPreferences.setMockInitialValues(<String, Object>{});
  final controller = FakeRunningController(
    settings: AppSettings()..language = 'en',
    store: await SettingsStore.open(),
    platform: PlatformService(),
  );
  addTearDown(controller.dispose);
  return controller;
}

void main() {
  setUpAll(() => ProfileCatalog.install(testCatalog()));
  setUp(AppBridge.resetInitializationForTests);

  testWidgets('outgoing inertia cannot hide the new tab build button', (
    tester,
  ) async {
    final controller = await _controller(tester, 393);
    await tester.pumpWidget(
      MaterialApp(home: HomeScreen(controller: controller)),
    );
    await tester.pumpAndSettle();
    final position = Scrollable.of(tester.element(find.byType(BasicsSection)))
        .position;
    unawaited(
      position.animateTo(
        400,
        duration: const Duration(milliseconds: 600),
        curve: Curves.linear,
      ),
    );
    await tester.tap(find.text(controller.strings.tabAudio));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 64));
    expect(position.pixels, greaterThan(24));
    final fab = find.byType(ExpressiveFab);
    expect(tester.widget<ExpressiveFab>(fab).visible, isTrue);
    // Return while the first visit to Setup is still moving and fading out.
    await tester.tap(
      find.descendant(
        of: find.byType(ExpressiveNavigationBar),
        matching: find.text(controller.strings.tabSetup),
      ),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 64));
    await tester.pumpAndSettle();
    expect(find.byType(BasicsSection), findsOneWidget);
    expect(tester.widget<ExpressiveFab>(fab).visible, isTrue);
  });

  testWidgets(
    'resizing the shell and setup panes preserves the entrance and editor',
    (tester) async {
      final controller = await _controller(tester, 599);
      await tester.pumpWidget(
        MaterialApp(home: HomeScreen(controller: controller)),
      );
      await tester.pumpAndSettle();
      final entrance = tester.state(find.byType(StaggeredEntrance));
      final editor = tester.state(find.byType(SettingTextField).first);
      for (final width in [601.0, 1007.0, 1008.0, 1007.0, 599.0]) {
        tester.view.physicalSize = Size(width, 720);
        await tester.pump();
        expect(tester.state(find.byType(StaggeredEntrance)), same(entrance));
        expect(tester.state(find.byType(SettingTextField).first), same(editor));
      }
    },
  );

  testWidgets(
    'starting on Task retains the hero transition and scrolls to the top',
    (tester) async {
      final controller = await _controller(tester, 393);
      controller.setUnfinishedProgress(true);
      await tester.pumpWidget(
        MaterialApp(home: HomeScreen(controller: controller)),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.text(controller.strings.tabTask));
      await tester.pumpAndSettle();
      final position = Scrollable.of(tester.element(find.byType(TaskSection)))
          .position;
      position.jumpTo(200);
      await tester.pumpAndSettle();
      expect(position.pixels, greaterThan(0));
      final visual = find
          .descendant(
            of: find.byType(TaskStatusHero),
            matching: find.byType(FadeThroughSwap),
          )
          .first;
      final heroTransition = tester.state(visual);
      await controller.runAction('build_continue');
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 48));
      expect(tester.state(visual), same(heroTransition));
      final button = tester.widget<ExpressiveFab>(find.byType(ExpressiveFab));
      expect(button.visible, isFalse);
      expect(button.label, controller.strings.buildContinue);
      expect(button.splitMenuItems, isNotEmpty);
      await tester.pump(const Duration(milliseconds: 500));
      expect(position.pixels, 0);
      final nav = tester.widget<ExpressiveNavigationBar>(
        find.byType(ExpressiveNavigationBar),
      );
      controller.fakeProgressText = 'Progress tick';
      controller.notify();
      await tester.pump();
      expect(find.text('Progress tick'), findsOneWidget);
      expect(tester.widget(find.byType(ExpressiveNavigationBar)), same(nav));
    },
  );

  testWidgets('wide task columns enter in sequence and resize without replay', (
    tester,
  ) async {
    final controller = await _controller(tester, 1000);
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: SingleChildScrollView(
            child: TaskSection(controller: controller),
          ),
        ),
      ),
    );
    await tester.pump(const Duration(milliseconds: 65));
    double opacity(Finder child) => tester
        .widget<Opacity>(
          find.ancestor(of: child, matching: find.byType(Opacity)).first,
        )
        .opacity;
    expect(opacity(find.byType(TaskStatusHero)), greaterThan(0));
    expect(opacity(find.text(controller.strings.sectionLog)), 0);
    await tester.pumpAndSettle();
    final hero = tester.element(find.byType(TaskStatusHero));
    tester.view.physicalSize = const Size(850, 720);
    await tester.pump();
    expect(tester.element(find.byType(TaskStatusHero)), same(hero));
    expect(opacity(find.text(controller.strings.sectionLog)), 1);
  });

  testWidgets('about columns retain the completed entrance across 860dp', (
    tester,
  ) async {
    final controller = await _controller(tester, 890);
    await tester.pumpWidget(
      MaterialApp(home: AuthorCreditsPage(strings: controller.strings)),
    );
    await tester.pumpAndSettle();
    final entrance = tester.state(find.byType(StaggeredEntrance));
    tester.view.physicalSize = const Size(900, 720);
    await tester.pump();
    expect(tester.state(find.byType(StaggeredEntrance)), same(entrance));
  });
}
