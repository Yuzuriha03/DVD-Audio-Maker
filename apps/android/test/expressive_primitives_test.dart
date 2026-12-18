import 'package:dvda_maker/src/theme/app_theme.dart';
import 'package:dvda_maker/src/ui/widgets/app_logo.dart';
import 'package:dvda_maker/src/ui/widgets/motion.dart';
import 'package:dvda_maker/src/ui/widgets/wavy_progress.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

Widget _frame(Widget child, {bool reduced = false}) => MediaQuery(
  data: MediaQueryData(disableAnimations: reduced),
  child: Directionality(
    textDirection: TextDirection.ltr,
    child: Center(child: child),
  ),
);

void main() {
  testWidgets(
    'reveal keeps spatial overshoot and stops on a motion preference change',
    (tester) async {
      Future<void> show(bool visible, {bool reduced = false}) =>
          tester.pumpWidget(
            _frame(
              AnimatedReveal(
                visible: visible,
                child: const SizedBox(
                  width: 100,
                  height: 100,
                  child: Text('details'),
                ),
              ),
              reduced: reduced,
            ),
          );
      await show(false);
      expect(find.text('details'), findsNothing);
      await show(true);
      final reveal = find.byType(AnimatedReveal);
      double height() => tester.getSize(reveal).height;
      await tester.pump(const Duration(milliseconds: 64));
      expect(height(), inExclusiveRange(0.0, 100.0));
      await tester.pump(const Duration(milliseconds: 200));
      expect(height(), greaterThan(100));
      await show(true, reduced: true);
      expect(height(), 100);
      await show(true);
      await show(false);
      await tester.pump(const Duration(milliseconds: 32));
      expect(height(), inExclusiveRange(0.0, 100.0));
      await show(false, reduced: true);
      expect(find.text('details'), findsNothing);
      expect(height(), 0);
    },
  );

  testWidgets('retargeting a spring preserves both position and velocity', (
    tester,
  ) async {
    late double value;
    Future<void> show(double target, {bool reduced = false}) =>
        tester.pumpWidget(
          _frame(
            SpringValue(
              value: target,
              spring: SpringCurve.fastSpatial,
              builder: (context, current, child) {
                value = current;
                return const SizedBox.shrink();
              },
            ),
            reduced: reduced,
          ),
        );
    await show(0);
    await show(1);
    await tester.pump(const Duration(milliseconds: 32));
    final before = value;
    expect(before, inExclusiveRange(0.0, 1.0));
    await show(0);
    expect(value, closeTo(before, 1e-6));
    await tester.pump(const Duration(milliseconds: 4));
    expect(value, greaterThan(before));
    await tester.pumpAndSettle();
    expect(value, 0);
    await show(1);
    await tester.pump(const Duration(milliseconds: 24));
    await show(1, reduced: true);
    expect(value, 1);
  });

  testWidgets('fade-through follows the effects tokens during a content swap', (
    tester,
  ) async {
    Future<void> show(int item) => tester.pumpWidget(
      _frame(FadeThroughSwap(child: Text('item $item', key: ValueKey(item)))),
    );
    await show(1);
    await show(2);
    final exit = SpringCurve.fastEffects.duration * 0.4;
    final enter = SpringCurve.defaultEffects.duration * 0.7;
    await tester.pump(exit * 0.5);
    expect(find.text('item 1'), findsOneWidget);
    expect(find.text('item 2'), findsNothing);
    await tester.pump(exit * 0.5 + enter * 0.1);
    expect(find.text('item 1'), findsNothing);
    expect(find.text('item 2'), findsOneWidget);
    expect(
      tester.widget<Opacity>(find.byType(Opacity)).opacity,
      inExclusiveRange(0, 1),
    );
    await tester.pump(enter);
    expect(tester.widget<Opacity>(find.byType(Opacity)).opacity, 1);
  });

  testWidgets(
    'a dialog scales and fades, respects its barrier and returns its result',
    (tester) async {
      final anchor = GlobalKey();
      await tester.pumpWidget(MaterialApp(home: SizedBox(key: anchor)));
      final result = showExpressiveDialog<bool>(
        context: anchor.currentContext!,
        barrierDismissible: false,
        builder: (context) => AlertDialog(
          title: const Text('Keep?'),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(context, true),
              child: const Text('OK'),
            ),
          ],
        ),
      );
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 32));
      final dialog = find.byType(AlertDialog);
      final scale = tester.widget<ScaleTransition>(
        find.ancestor(of: dialog, matching: find.byType(ScaleTransition)).first,
      );
      final fade = tester.widget<FadeTransition>(
        find.ancestor(of: dialog, matching: find.byType(FadeTransition)).first,
      );
      expect(scale.scale.value, inExclusiveRange(0.92, 1.0));
      expect(fade.opacity.value, inExclusiveRange(0.0, 1.0));
      await tester.pumpAndSettle();
      await tester.tapAt(const Offset(10, 10));
      await tester.pumpAndSettle();
      expect(dialog, findsOneWidget);
      final route = ModalRoute.of(tester.element(dialog))!;
      expect(route.reverseTransitionDuration, SpringCurve.fastEffects.duration);
      await tester.tap(find.text('OK'));
      await tester.pump();
      var previous = 1.0;
      for (var i = 0; i < 4; i++) {
        await tester.pump(SpringCurve.fastEffects.duration * 0.2);
        final current = scale.scale.value;
        expect(current, inInclusiveRange(0.92, previous));
        previous = current;
      }
      expect(previous, lessThan(0.95));
      await tester.pump(
        SpringCurve.fastEffects.duration * 0.2 +
            const Duration(milliseconds: 1),
      );
      await tester.pump();
      expect(dialog, findsNothing);
      await tester.pumpAndSettle();
      expect(await result, isTrue);
    },
  );

  testWidgets('dismissing mid-entry shrinks from the current dialog scale', (
    tester,
  ) async {
    final anchor = GlobalKey();
    await tester.pumpWidget(MaterialApp(home: SizedBox(key: anchor)));
    final result = showExpressiveDialog<void>(
      context: anchor.currentContext!,
      builder: (context) => const AlertDialog(title: Text('Early exit')),
    );
    await tester.pump();
    await tester.pump(SpringCurve.fastSpatial.duration * 0.4);
    final dialog = find.byType(AlertDialog);
    final scale = tester
        .widget<ScaleTransition>(
          find
              .ancestor(of: dialog, matching: find.byType(ScaleTransition))
              .first,
        )
        .scale;
    final before = scale.value;
    Navigator.pop(tester.element(dialog));
    await tester.pump();
    expect(scale.value, closeTo(before, 1e-6));
    await tester.pump(const Duration(milliseconds: 16));
    expect(scale.value, lessThan(before));
    await tester.pumpAndSettle();
    await result;
    expect(dialog, findsNothing);
  });

  testWidgets(
    'reduced motion skips both dialog transitions and keeps barrier dismissal',
    (tester) async {
      final anchor = GlobalKey();
      await tester.pumpWidget(
        MaterialApp(
          home: MediaQuery(
            data: const MediaQueryData(disableAnimations: true),
            child: SizedBox(key: anchor),
          ),
        ),
      );
      final result = showExpressiveDialog<bool>(
        context: anchor.currentContext!,
        builder: (context) => const AlertDialog(title: Text('Instant')),
      );
      await tester.pump();
      final dialog = find.byType(AlertDialog);
      final route = ModalRoute.of(tester.element(dialog))!;
      expect(route.transitionDuration, Duration.zero);
      expect(route.reverseTransitionDuration, Duration.zero);
      expect(route.animation!.value, 1);
      await tester.tapAt(const Offset(10, 10));
      await tester.pump();
      expect(dialog, findsNothing);
      expect(await result, isNull);
    },
  );

  testWidgets(
    'logo compresses on press and releases after gesture cancellation',
    (tester) async {
      await tester.pumpWidget(
        const MaterialApp(
          home: Center(child: ExpressiveAppLogo(interactive: true)),
        ),
      );
      final logo = find.byType(ExpressiveAppLogo);
      double scale() => tester
          .widget<Transform>(
            find.descendant(of: logo, matching: find.byType(Transform)).first,
          )
          .transform
          .entry(0, 0);
      final press = await tester.startGesture(tester.getCenter(logo));
      await tester.pump(const Duration(milliseconds: 110));
      await tester.pump(const Duration(milliseconds: 60));
      expect(scale(), lessThan(1));
      await press.cancel();
      await tester.pumpAndSettle();
      expect(scale(), 1);
      final held = await tester.startGesture(tester.getCenter(logo));
      await tester.pump(const Duration(milliseconds: 110));
      await tester.pumpAndSettle();
      expect(scale(), closeTo(0.94, 0.001));
      await held.up();
      expect(tester.binding.hasScheduledFrame, isTrue);
      await tester.pumpAndSettle();
      expect(scale(), 1);
    },
  );

  testWidgets(
    'departing icons fade immediately and reject taps during overlap',
    (tester) async {
      var tapped = 0;
      Future<void> show(int index) => tester.pumpWidget(
        _frame(
          FadeScaleSwitch(
            child: GestureDetector(
              key: ValueKey(index),
              behavior: HitTestBehavior.opaque,
              onTap: () => tapped = index,
              child: SizedBox.square(dimension: 40, child: Text('icon $index')),
            ),
          ),
        ),
      );
      await show(1);
      await show(2);
      await tester.pump(const Duration(milliseconds: 48));
      final fade = find.ancestor(
        of: find.text('icon 1'),
        matching: find.byType(FadeTransition),
      );
      expect(
        tester.widget<FadeTransition>(fade).opacity.value,
        inExclusiveRange(0.0, 0.5),
      );
      await tester.tap(find.text('icon 2'));
      expect(tapped, 2);
      await tester.pumpAndSettle();
      expect(find.text('icon 1'), findsNothing);
    },
  );

  testWidgets(
    'frequent progress updates keep the arc moving at its current velocity',
    (tester) async {
      Future<void> show(double target, {bool reduced = false}) =>
          tester.pumpWidget(
            _frame(
              WavyCircularProgress(value: target, animating: false),
              reduced: reduced,
            ),
          );
      double arc() {
        final dynamic painter = tester
            .widget<CustomPaint>(find.byType(CustomPaint))
            .painter;
        return painter.value as double;
      }

      await show(0.5);
      expect(arc(), 0);
      await tester.pump(const Duration(milliseconds: 149));
      final previous = arc();
      await tester.pump(const Duration(milliseconds: 1));
      final before = arc();
      expect(before, inExclusiveRange(previous, 0.5));
      await show(0.55);
      expect(arc(), closeTo(before, 1e-6));
      await tester.pump(const Duration(milliseconds: 1));
      expect(arc() - before, greaterThan((before - previous) * 0.9));
      await show(1.5);
      await tester.pumpAndSettle();
      expect(arc(), 1);
      await show(0);
      await tester.pump(const Duration(milliseconds: 20));
      expect(arc(), inExclusiveRange(0, 1));
      await show(-1, reduced: true);
      expect(arc(), 0);
      await tester.pumpAndSettle();
    },
  );

  testWidgets(
    'stopping a wave smoothly flattens it, then stops scheduling frames',
    (tester) async {
      Future<void> show(bool animating, {bool reduced = false}) =>
          tester.pumpWidget(
            _frame(
              WavyCircularProgress(value: 0.5, animating: animating),
              reduced: reduced,
            ),
          );
      dynamic arc() =>
          tester.widget<CustomPaint>(find.byType(CustomPaint)).painter;
      await show(true);
      await tester.pump(const Duration(seconds: 1));
      final amplitude = arc().amplitude as double;
      expect(amplitude, greaterThan(0));
      await show(false);
      expect(arc().amplitude, amplitude);
      await tester.pump(const Duration(milliseconds: 48));
      expect(arc().amplitude, inExclusiveRange(0.0, amplitude));
      await tester.pumpAndSettle();
      expect(arc().amplitude, 0);
      expect(arc().value, 0.5);
      await show(true);
      await tester.pump(const Duration(milliseconds: 48));
      expect(arc().amplitude, greaterThan(0));
      await show(true, reduced: true);
      expect(arc().amplitude, 0);
      await tester.pumpAndSettle();
    },
  );

  testWidgets(
    'WavyLinearProgress interpolates determinate values, supports indeterminate mode, and flattens under reduced motion',
    (tester) async {
      Future<void> show(
        double? target, {
        bool animating = true,
        bool reduced = false,
      }) => tester.pumpWidget(
        MaterialApp(
          theme: AppTheme.light(),
          home: Scaffold(
            body: _frame(
              SizedBox(
                width: 240,
                child: WavyLinearProgress(
                  value: target,
                  animating: animating,
                ),
              ),
              reduced: reduced,
            ),
          ),
        ),
      );

      dynamic wave() => tester
          .widget<CustomPaint>(
            find.descendant(
              of: find.byType(WavyLinearProgress),
              matching: find.byType(CustomPaint),
            ),
          )
          .painter;

      await show(0.25, animating: false);
      await tester.pumpAndSettle();
      expect(wave().value, closeTo(0.25, 1e-6));
      expect(wave().amplitude, 0);

      await show(0.75, animating: true);
      await tester.pump(const Duration(milliseconds: 48));
      expect(wave().value as double, inExclusiveRange(0.25, 0.75));
      expect(wave().amplitude as double, greaterThan(0));

      await show(null, animating: true);
      await tester.pump(const Duration(milliseconds: 48));
      expect(wave().value, isNull);
      expect(wave().amplitude as double, greaterThan(0));

      await show(0.5, animating: true, reduced: true);
      await tester.pumpAndSettle();
      expect(wave().value, closeTo(0.5, 1e-6));
      expect(wave().amplitude, 0);
    },
  );
}
