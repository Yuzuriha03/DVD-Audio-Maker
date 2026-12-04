import 'dart:ui' as ui;

import 'package:dvda_maker/bridge.dart';
import 'package:dvda_maker/src/models/app_settings.dart';
import 'package:dvda_maker/src/models/profile_catalog.dart';
import 'package:dvda_maker/src/services/app_controller.dart';
import 'package:dvda_maker/src/services/platform_service.dart';
import 'package:dvda_maker/src/services/settings_store.dart';
import 'package:dvda_maker/src/theme/app_theme.dart';
import 'package:dvda_maker/src/ui/home_screen.dart';
import 'package:dvda_maker/src/ui/settings_page.dart';
import 'package:dvda_maker/src/ui/widgets/expressive.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'profile_catalog_fixture.dart';

final GlobalKey captureKey = GlobalKey();

/// Mean RGB of [rect] in the captured frame.
Future<List<int>> regionMean(WidgetTester tester, Rect rect) async {
  final boundary = tester.renderObject<RenderRepaintBoundary>(
    find.byKey(captureKey),
  );
  final image = await boundary.toImage();
  final data = await image.toByteData(format: ui.ImageByteFormat.rawRgba);
  final bytes = data!.buffer.asUint8List();
  final width = image.width;
  var r = 0, g = 0, b = 0, n = 0;
  for (var y = rect.top.toInt(); y < rect.bottom.toInt(); y++) {
    for (var x = rect.left.toInt(); x < rect.right.toInt(); x++) {
      final i = (y * width + x) * 4;
      r += bytes[i];
      g += bytes[i + 1];
      b += bytes[i + 2];
      n++;
    }
  }
  image.dispose();
  return <int>[r ~/ n, g ~/ n, b ~/ n];
}

List<int> rgbOf(Color color) {
  final argb = color.toARGB32();
  return <int>[(argb >> 16) & 0xFF, (argb >> 8) & 0xFF, argb & 0xFF];
}

void main() {
  setUpAll(() => ProfileCatalog.install(testCatalog()));
  setUp(AppBridge.resetInitializationForTests);

  testWidgets('the android transition paints the pages tone', (tester) async {
    final theme = AppTheme.dark();
    final scheme = theme.colorScheme;
    final builder = theme.pageTransitionsTheme.builders[TargetPlatform.android];
    expect(builder, isA<PredictiveBackPageTransitionsBuilder>());
    expect(
      (builder! as PredictiveBackPageTransitionsBuilder).fallbackColor,
      scheme.surfaceContainer,
    );
  });

  testWidgets('pushing a page keeps the background tone', (tester) async {
    final scheme = AppTheme.dark().colorScheme;
    final navKey = GlobalKey<NavigatorState>();
    await tester.pumpWidget(
      RepaintBoundary(
        key: captureKey,
        child: MaterialApp(
          theme: AppTheme.dark(),
          navigatorKey: navKey,
          home: Scaffold(
            backgroundColor: scheme.surfaceContainer,
            body: const SizedBox.expand(),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    final expected = rgbOf(scheme.surfaceContainer);

    navKey.currentState!.push(
      MaterialPageRoute<void>(
        builder: (_) => Scaffold(
          backgroundColor: scheme.surfaceContainer,
          body: const SizedBox.expand(),
        ),
      ),
    );
    for (var frame = 0; frame < 20; frame++) {
      await tester.pump(const Duration(milliseconds: 16));
      final rgb = await tester.runAsync(
        () => regionMean(tester, const Rect.fromLTWH(100, 100, 40, 40)),
      );
      // A darker tone between the two pages reads as a flash.
      for (var channel = 0; channel < 3; channel++) {
        expect(
          rgb![channel],
          closeTo(expected[channel], 3),
          reason: 'frame $frame channel $channel is $rgb, expected $expected',
        );
      }
    }
  });

  testWidgets('the settings route plays its own entrance', (tester) async {
    SharedPreferences.setMockInitialValues(<String, Object>{});
    final controller = AppController(
      settings: AppSettings(),
      store: await SettingsStore.open(),
      platform: PlatformService(),
    );
    addTearDown(controller.dispose);
    // Phone metrics: the compact layout keeps the header actions on screen.
    tester.view.physicalSize = const Size(1168, 1712);
    tester.view.devicePixelRatio = 2.75;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      RepaintBoundary(
        key: captureKey,
        child: MaterialApp(
          theme: AppTheme.dark(),
          home: HomeScreen(controller: controller),
        ),
      ),
    );
    await tester.pumpAndSettle();

    final gear = find.byIcon(Icons.settings_outlined);
    expect(gear, findsOneWidget);
    await tester.tap(gear);
    // The push starts the route transition; give it a frame to build the page.
    for (
      var frame = 0;
      frame < 4 && find.byType(SettingsPage).evaluate().isEmpty;
      frame++
    ) {
      await tester.pump(const Duration(milliseconds: 16));
    }

    final settings = find.byType(SettingsPage);
    expect(settings, findsOneWidget);
    final route = ModalRoute.of(settings.evaluate().first)!;
    // A snapshot would freeze the page's own entrance for the whole transition
    // and pop the content in when it ends.
    expect(route.allowSnapshotting, isFalse);
    final snapshots = find.ancestor(
      of: settings,
      matching: find.byType(SnapshotWidget),
    );
    expect(snapshots, findsWidgets);

    final scheme = AppTheme.dark().colorScheme;
    final background = rgbOf(scheme.surfaceContainer);
    final card = find
        .descendant(
          of: find
              .descendant(of: settings, matching: find.byType(SettingsGroup))
              .first,
          matching: find.byType(Material),
        )
        .first;

    var frozenFrames = 0;
    var sampledFrames = 0;
    var paintedBeforeArrival = false;
    for (var frame = 0; frame < 40 && route.animation!.isAnimating; frame++) {
      await tester.pump(const Duration(milliseconds: 16));
      for (final element in snapshots.evaluate()) {
        if ((element.widget as SnapshotWidget).controller.allowSnapshotting) {
          frozenFrames++;
        }
      }
      // The route fades the page in over the first 75% of the transition, so
      // from then on only the page's own entrance decides what the card shows.
      if (route.animation!.value < 0.8) {
        continue;
      }
      sampledFrames++;
      final rect = tester.getRect(card);
      final rgb = await tester.runAsync(
        () => regionMean(
          tester,
          Rect.fromLTWH(rect.left + 6, rect.center.dy - 4, 8, 8),
        ),
      );
      final deltas = <int>[
        (rgb![0] - background[0]).abs(),
        (rgb[1] - background[1]).abs(),
        (rgb[2] - background[2]).abs(),
      ];
      if (deltas.any((value) => value > 2)) {
        paintedBeforeArrival = true;
      }
    }

    expect(
      frozenFrames,
      isZero,
      reason: 'the settings page was frozen in a snapshot',
    );
    expect(
      sampledFrames,
      greaterThan(0),
      reason: 'the transition never reached 80%',
    );
    expect(
      paintedBeforeArrival,
      isTrue,
      reason: 'the page entrance did not play while the route was animating',
    );
    await tester.pumpAndSettle();
    expect(find.byType(SettingsPage), findsOneWidget);
  });
}