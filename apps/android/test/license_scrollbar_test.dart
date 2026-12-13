import 'package:dvda_maker/src/models/app_settings.dart';
import 'package:dvda_maker/src/models/profile_catalog.dart';
import 'package:dvda_maker/src/services/app_controller.dart';
import 'package:dvda_maker/src/services/platform_service.dart';
import 'package:dvda_maker/src/services/settings_store.dart';
import 'package:dvda_maker/src/ui/home_screen.dart';
import 'package:dvda_maker/src/ui/widgets/page_header.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'profile_catalog_fixture.dart';

Future<AppController> _controller() async {
  SharedPreferences.setMockInitialValues(<String, Object>{});
  return AppController(
    settings: AppSettings(),
    store: await SettingsStore.open(),
    platform: PlatformService(),
  );
}

void main() {
  setUpAll(() => ProfileCatalog.install(testCatalog()));

  testWidgets('the license scrollbar sits on the screen edge', (tester) async {
    // A wide window with a side inset: the scroll view has to fill the width
    // (license text is only as wide as its longest line) and the thumb must
    // not be pushed inward by the system insets.
    //
    // This file owns the license asset load: a bundle future created in an
    // earlier test's fake-async zone can never be observed here.
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    final controller = await _controller();
    addTearDown(controller.dispose);
    await tester.pumpWidget(
      MaterialApp(
        builder: (context, child) => MediaQuery(
          data: MediaQuery.of(context)
              .copyWith(padding: const EdgeInsets.only(right: 48, bottom: 24)),
          child: child!,
        ),
        home: HomeScreen(controller: controller),
      ),
    );
    await tester.pumpAndSettle();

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
    await tester.scrollUntilVisible(
      find.text('LICENSE'),
      200,
      scrollable: find.byType(Scrollable).last,
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('LICENSE'));
    await tester.pumpAndSettle();

    final view = find.byType(CustomScrollView);
    expect(view, findsOneWidget);
    final route =
        ModalRoute.of(tester.element(view))! as MaterialPageRoute<void>;
    expect(route.allowSnapshotting, isFalse);
    expect(
      tester.widget<PageHeader>(find.byType(PageHeader)).implyLeading,
      isTrue,
    );
    expect(find.byType(BackButton), findsOneWidget);
    final gesture = await tester.startGesture(tester.getCenter(view));
    await gesture.moveBy(const Offset(0, -200));
    await tester.pump();
    await gesture.up();
    await tester.pump();

    // The bar spans the whole window, so its thumb ends on the screen edge.
    final bar = tester.getRect(find.byType(Scrollbar));
    expect(bar.width, 1280);
    expect(bar.right, 1280);
    // Material insets the thumb by MediaQuery.padding; the bar must not see
    // the side inset that a wide screen reports.
    final barContext = find.byType(Scrollbar).evaluate().single;
    expect(MediaQuery.paddingOf(barContext), EdgeInsets.zero);
    // The text keeps clear of that inset instead.
    final text = tester.getRect(
      find
          .descendant(
            of: find.byType(SelectionArea),
            matching: find.byType(Text),
          )
          .first,
    );
    expect(text.right, lessThanOrEqualTo(1280 - 48 - 18 + 0.5));
  });
}
