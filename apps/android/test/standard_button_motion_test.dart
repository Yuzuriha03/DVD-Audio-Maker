import 'package:dvda_maker/src/theme/app_theme.dart';
import 'package:dvda_maker/src/ui/widgets/spring_button.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

Widget _host({required VoidCallback? onPressed, bool reduced = false}) =>
    MaterialApp(
      theme: AppTheme.light(disableAnimations: reduced),
      themeAnimationDuration: Duration.zero,
      home: MediaQuery(
        data: MediaQueryData(disableAnimations: reduced),
        child: Scaffold(
          body: Center(
            child: SpringButton(
              builder: (states) => FilledButton(
                statesController: states,
                onPressed: onPressed,
                child: const Text('Start'),
              ),
            ),
          ),
        ),
      ),
    );

final _surface = find.descendant(
  of: find.byType(FilledButton),
  matching: find.byType(Material),
);

double _scale(WidgetTester tester, Finder finder) =>
    tester.renderObject<RenderBox>(finder).getTransformTo(null).entry(0, 0);

void main() {
  test('all standard button themes respect reduced motion', () {
    for (final reduced in [false, true]) {
      for (final theme in [
        AppTheme.light(disableAnimations: reduced),
        AppTheme.dark(disableAnimations: reduced),
      ]) {
        for (final style in [
          theme.filledButtonTheme.style,
          theme.elevatedButtonTheme.style,
          theme.outlinedButtonTheme.style,
          theme.textButtonTheme.style,
          theme.iconButtonTheme.style,
          theme.segmentedButtonTheme.style,
        ]) {
          expect(
            style!.animationDuration,
            reduced ? Duration.zero : AppTheme.buttonMorphDuration,
          );
        }
      }
    }
  });

  testWidgets('icon buttons respect reduced motion animationDuration', (
    tester,
  ) async {
    for (final reduced in [false, true]) {
      await tester.pumpWidget(
        MaterialApp(
          theme: AppTheme.light(disableAnimations: reduced),
          themeAnimationDuration: Duration.zero,
          home: Scaffold(
            body: Center(
              child: IconButton.filledTonal(
                onPressed: () {},
                icon: const Icon(Icons.refresh_rounded),
              ),
            ),
          ),
        ),
      );
      final material = find.descendant(
        of: find.byType(IconButton),
        matching: find.byType(Material),
      );
      expect(
        tester.widget<Material>(material).animationDuration,
        reduced ? Duration.zero : AppTheme.buttonMorphDuration,
      );
    }
  });

  testWidgets('button surface and label share velocity on a quick tap', (
    tester,
  ) async {
    var taps = 0;
    await tester.pumpWidget(_host(onPressed: () => taps++));
    final bounds = tester.getRect(find.byType(SpringButton));
    final press = await tester.startGesture(bounds.center);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 32));
    final pressed = _scale(tester, _surface);
    expect(pressed, inExclusiveRange(0.96, 1.0));
    expect(_scale(tester, find.text('Start')), closeTo(pressed, 1e-6));
    expect(tester.getRect(find.byType(SpringButton)), bounds);

    await press.up();
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 4));
    expect(_scale(tester, _surface), lessThan(pressed));
    await tester.pumpAndSettle();
    expect(_scale(tester, _surface), 1);
    expect(taps, 1);
  });

  testWidgets('disabling a held button cancels its press', (tester) async {
    var taps = 0;
    final enabled = _host(onPressed: () => taps++);
    await tester.pumpWidget(enabled);
    final press = await tester.startGesture(tester.getCenter(_surface));
    await tester.pumpAndSettle();
    expect(_scale(tester, _surface), closeTo(0.96, 1e-6));
    await tester.pumpWidget(_host(onPressed: null));
    await tester.pumpAndSettle();
    expect(_scale(tester, _surface), 1);
    await press.up();
    await tester.pumpWidget(enabled);
    await tester.pumpAndSettle();
    expect(taps, 0);
    expect(_scale(tester, _surface), 1);
    await tester.tap(_surface);
    expect(taps, 1);
  });

  testWidgets('reduced motion takes effect during and after a press', (
    tester,
  ) async {
    await tester.pumpWidget(_host(onPressed: () {}));
    final press = await tester.startGesture(tester.getCenter(_surface));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 32));
    expect(_scale(tester, _surface), lessThan(1));
    await tester.pumpWidget(_host(onPressed: () {}, reduced: true));
    expect(_scale(tester, _surface), 1);
    expect(tester.widget<Material>(_surface).animationDuration, Duration.zero);
    await press.cancel();
    await tester.pumpAndSettle();
    final next = await tester.startGesture(tester.getCenter(_surface));
    await tester.pumpAndSettle();
    expect(_scale(tester, _surface), 1);
    await next.up();
  });

  testWidgets(
    'SpringButton.icon scales IconButton variants toward 0.94 and honors disable/reduced motion',
    (tester) async {
      Widget iconHost({
        required VoidCallback? onPressed,
        required bool tonal,
        bool reduced = false,
      }) => MaterialApp(
        theme: AppTheme.light(disableAnimations: reduced),
        themeAnimationDuration: Duration.zero,
        home: MediaQuery(
          data: MediaQueryData(disableAnimations: reduced),
          child: Scaffold(
            body: Center(
              child: SpringButton.icon(
                builder: (states) => tonal
                    ? IconButton.filledTonal(
                        statesController: states,
                        onPressed: onPressed,
                        icon: const Icon(Icons.refresh_rounded),
                      )
                    : IconButton(
                        statesController: states,
                        onPressed: onPressed,
                        icon: const Icon(Icons.settings_outlined),
                      ),
              ),
            ),
          ),
        ),
      );

      final surface = find.descendant(
        of: find.byType(IconButton),
        matching: find.byType(Material),
      );

      for (final tonal in [false, true]) {
        var taps = 0;
        await tester.pumpWidget(
          iconHost(onPressed: () => taps++, tonal: tonal),
        );
        await tester.pumpAndSettle();

        final press = await tester.startGesture(tester.getCenter(surface));
        await tester.pump();
        await tester.pump(const Duration(milliseconds: 32));
        expect(_scale(tester, surface), inExclusiveRange(0.94, 1.0));
        await tester.pumpAndSettle();
        expect(_scale(tester, surface), closeTo(0.94, 1e-6));

        await press.up();
        await tester.pumpAndSettle();
        expect(_scale(tester, surface), 1);
        expect(taps, 1);

        final held = await tester.startGesture(tester.getCenter(surface));
        await tester.pumpAndSettle();
        expect(_scale(tester, surface), closeTo(0.94, 1e-6));
        await tester.pumpWidget(iconHost(onPressed: null, tonal: tonal));
        await tester.pumpAndSettle();
        expect(_scale(tester, surface), 1);
        await held.up();

        await tester.pumpWidget(
          iconHost(onPressed: () => taps++, tonal: tonal, reduced: true),
        );
        await tester.pumpAndSettle();
        final reducedPress = await tester.startGesture(
          tester.getCenter(surface),
        );
        await tester.pumpAndSettle();
        expect(_scale(tester, surface), 1);
        await reducedPress.up();
        await tester.pumpAndSettle();
        expect(taps, 2);
      }
    },
  );
}
