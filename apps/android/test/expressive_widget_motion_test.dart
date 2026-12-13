import 'package:dvda_maker/src/ui/widgets/expressive.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

Widget _host(Widget child, {bool reduced = false, double width = 380}) =>
    MaterialApp(
      home: MediaQuery(
        data: MediaQueryData(disableAnimations: reduced),
        child: Scaffold(
          body: Center(
            child: SizedBox(width: width, child: child),
          ),
        ),
      ),
    );

const _frame = Duration(milliseconds: 32);

void _between(Color? value, Color? start, Color? end) {
  expect(value, isNotNull);
  expect(value, isNot(start));
  expect(value, isNot(end));
}

double _scale(WidgetTester tester, Finder child) => tester
    .widget<Transform>(
      find.ancestor(of: child, matching: find.byType(Transform)).first,
    )
    .transform
    .entry(0, 0);

void main() {
  testWidgets(
    'statistics animate the warning count but keep the timer steady',
    (tester) async {
      Widget stats(int count) => _host(
        Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            StatBlock(icon: Icons.timer, label: 'Time', value: '00:0$count'),
            StatBlock(
              icon: Icons.warning,
              label: 'Notices',
              value: '$count',
              highlight: count > 0,
            ),
          ],
        ),
      );
      final warning = find.byIcon(Icons.warning);
      Color? icon() => tester.widget<Icon>(warning).color;
      Color? text(String label) =>
          tester.widget<Text>(find.text(label)).style!.color;
      Color? fill() =>
          (tester
                      .widget<Container>(
                        find
                            .ancestor(
                              of: warning,
                              matching: find.byType(Container),
                            )
                            .first,
                      )
                      .decoration!
                  as BoxDecoration)
              .color;

      await tester.pumpWidget(stats(0));
      final before = [fill(), icon(), text('0')];
      await tester.pumpWidget(stats(1));
      expect([fill(), icon(), text('1')], before);
      expect(_scale(tester, find.text('1')), lessThan(1));
      expect(_scale(tester, find.text('00:01')), 1);
      await tester.pump(_frame);
      final mid = [fill(), icon(), text('1')];
      expect(icon(), text('Notices'));
      await tester.pumpAndSettle();
      final after = [fill(), icon(), text('1')];
      for (var i = 0; i < before.length; i++) {
        _between(mid[i], before[i], after[i]);
      }
      await tester.pumpWidget(stats(2));
      expect(_scale(tester, find.text('2')), lessThan(1));
      await tester.pumpAndSettle();
    },
  );

  testWidgets(
    'shape and note icons blend with the fill and swap their glyphs',
    (tester) async {
      Widget panel(bool active, {bool reduced = false}) => _host(
        Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            ShapeIcon(
              icon: active ? Icons.done : Icons.album,
              background: active ? Colors.red : Colors.blue,
              foreground: active ? Colors.white : Colors.black,
            ),
            NoteCard(
              text: 'Note',
              tone: active ? NoteTone.error : NoteTone.info,
            ),
          ],
        ),
        reduced: reduced,
      );
      Color? icon(IconData glyph) =>
          IconTheme.of(tester.element(find.byIcon(glyph))).color;
      Color? note() =>
          DefaultTextStyle.of(tester.element(find.text('Note'))).style.color;
      Color? fill() =>
          (tester
                      .widget<Container>(
                        find
                            .descendant(
                              of: find.byType(NoteCard),
                              matching: find.byType(Container),
                            )
                            .first,
                      )
                      .decoration!
                  as BoxDecoration)
              .color;
      await tester.pumpWidget(panel(false));
      final oldNote = note();
      final oldFill = fill();
      await tester.pumpWidget(panel(true));
      expect(find.byIcon(Icons.album), findsOneWidget);
      expect(find.byIcon(Icons.info_outline_rounded), findsOneWidget);
      expect(icon(Icons.done), Colors.black);
      expect(note(), oldNote);
      expect(fill(), oldFill);
      await tester.pump(_frame);
      _between(icon(Icons.done), Colors.white, Colors.black);
      final midNote = note();
      final midFill = fill();
      expect(icon(Icons.error_outline_rounded), midNote);
      await tester.pumpAndSettle();
      _between(midNote, oldNote, note());
      _between(midFill, oldFill, fill());
      expect(find.byIcon(Icons.album), findsNothing);
      await tester.pumpWidget(panel(false, reduced: true));
      expect(icon(Icons.album), Colors.black);
      expect(find.byIcon(Icons.done), findsNothing);
      expect(note(), oldNote);
    },
  );

  testWidgets(
    'choice press, selection, and disabled opacity animate independently',
    (tester) async {
      Widget choice(bool selected, {bool enabled = true}) => _host(
        ChoiceCard(
          title: 'LPCM',
          description: 'Uncompressed',
          icon: Icons.album,
          selected: selected,
          onSelected: enabled ? () {} : null,
        ),
      );
      final card = find.byType(ChoiceCard);
      final material = find
          .descendant(of: card, matching: find.byType(Material))
          .first;
      Color? fill() => tester.widget<Material>(material).color;
      Color? text(String label) =>
          tester.widget<Text>(find.text(label)).style!.color;
      List<Color?> colors() => [fill(), text('LPCM'), text('Uncompressed')];
      await tester.pumpWidget(choice(false));
      await tester.pumpAndSettle();
      final before = colors();
      final gesture = await tester.startGesture(tester.getCenter(card));
      await tester.pump(const Duration(milliseconds: 120));
      await tester.pump(_frame);
      expect(_scale(tester, material), lessThan(1));
      await gesture.cancel();
      await tester.pumpAndSettle();
      expect(_scale(tester, material), 1);

      await tester.pumpWidget(choice(true));
      expect(colors(), before);
      await tester.pump(_frame);
      final mid = colors();
      await tester.pumpAndSettle();
      final after = colors();
      for (var i = 0; i < before.length; i++) {
        _between(mid[i], before[i], after[i]);
      }
      await tester.pumpWidget(choice(true, enabled: false));
      await tester.pump(_frame);
      final fade = find
          .ancestor(
            of: find.text('LPCM'),
            matching: find.byType(FadeTransition),
          )
          .first;
      expect(
        tester.widget<FadeTransition>(fade).opacity.value,
        inExclusiveRange(0.5, 1),
      );
      await tester.pumpAndSettle();
      expect(tester.widget<FadeTransition>(fade).opacity.value, 0.5);
    },
  );

  testWidgets(
    'path selection fades its action without rewrapping the subtitle',
    (tester) async {
      Widget path(String value, {bool reduced = false}) => _host(
        PathTile(
          title: 'Font',
          value: value,
          chooseLabel: 'Choose',
          emptyLabel: 'Empty',
          browseTooltip: 'Replace',
          clearTooltip: 'Clear',
          onBrowse: () {},
          onClear: () {},
        ),
        width: 300,
        reduced: reduced,
      );
      const longPath = 'Music/Disc 1/Booklet/Fonts/Noto-Sans-CJK-Regular.ttf';
      final tile = find.byType(PathTile);
      await tester.pumpWidget(path(''));
      final width = tester.getSize(find.text('Font')).width;
      final height = tester.getSize(tile).height;
      await tester.pumpWidget(path(longPath));
      expect(tester.getSize(find.text('Font')).width, width);
      await tester.pump(_frame);
      final fade = find
          .ancestor(of: find.text('Choose'), matching: find.byType(Opacity))
          .first;
      expect(tester.widget<Opacity>(fade).opacity, inExclusiveRange(0, 1));
      final midHeight = tester.getSize(tile).height;
      await tester.pumpAndSettle();
      expect(tester.getSize(find.text('Font')).width, width);
      expect(midHeight, inExclusiveRange(height, tester.getSize(tile).height));
      expect(find.byTooltip('Clear'), findsOneWidget);
      await tester.pumpWidget(path('', reduced: true));
      expect(tester.getSize(find.text('Font')).width, width);
      expect(find.byTooltip('Clear'), findsNothing);
    },
  );

  testWidgets('setting rows dim the trailing and below content together', (
    tester,
  ) async {
    Widget tile(bool enabled) => _host(
      SettingTile(
        title: 'Output',
        trailing: const Icon(Icons.edit),
        below: const Text('Content'),
        enabled: enabled,
      ),
    );
    await tester.pumpWidget(tile(true));
    await tester.pumpWidget(tile(false));
    await tester.pump(_frame);
    final fade = find
        .ancestor(
          of: find.byIcon(Icons.edit),
          matching: find.byType(FadeTransition),
        )
        .first;
    final amount = tester.widget<FadeTransition>(fade).opacity.value;
    expect(amount, inExclusiveRange(0.38, 1));
    final below = find
        .ancestor(
          of: find.text('Content'),
          matching: find.byType(FadeTransition),
        )
        .first;
    expect(tester.widget<FadeTransition>(below).opacity.value, amount);
    await tester.pumpAndSettle();
    expect(tester.widget<FadeTransition>(below).opacity.value, 0.38);
  });

  testWidgets('switches and path buttons own their disabled appearance', (
    tester,
  ) async {
    var tapped = false;
    final controls = Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        SwitchTile(
          title: 'Switch',
          value: true,
          enabled: false,
          onChanged: (_) => tapped = true,
        ),
        for (final value in ['', 'edit', 'clear'])
          PathTile(
            title: 'Path',
            value: value,
            chooseLabel: 'Choose',
            emptyLabel: 'Empty',
            browseTooltip: 'Replace',
            clearTooltip: 'Clear',
            enabled: false,
            onBrowse: () => tapped = true,
            onClear: value == 'clear' ? () => tapped = true : null,
          ),
      ],
    );
    for (final reduced in [false, true]) {
      await tester.pumpWidget(_host(controls, reduced: reduced));
      await tester.pumpAndSettle();
      expect(tester.widget<Switch>(find.byType(Switch)).onChanged, isNull);
      for (final button in [
        find.byType(Switch),
        find.text('Choose'),
        find.byIcon(Icons.edit_outlined),
        find.byIcon(Icons.close_rounded),
      ]) {
        expect(
          find.ancestor(of: button, matching: find.byType(AnimatedOpacity)),
          findsNothing,
        );
        await tester.tap(button, warnIfMissed: false);
      }
      expect(tapped, isFalse);
    }
  });

  testWidgets('live subtitle counters update without restarting the fade', (
    tester,
  ) async {
    for (final value in [1, 12, 128]) {
      await tester.pumpWidget(
        _host(
          SettingTile(
            title: 'Space',
            subtitle: '$value GB',
            subtitleKey: 'capacity',
          ),
        ),
      );
      final opacity = find
          .ancestor(of: find.text('$value GB'), matching: find.byType(Opacity))
          .first;
      expect(tester.widget<Opacity>(opacity).opacity, 1);
      expect(find.textContaining(' GB'), findsOneWidget);
      await tester.pump(_frame);
    }
  });

  testWidgets(
    'split menu compresses on press and changes both colors when disabled',
    (tester) async {
      Widget button(bool enabled) => _host(
        ExpressiveSplitButton(
          label: 'Resume',
          onPressed: enabled ? () {} : null,
          items: [ExpressiveSplitMenuItem(label: 'Restart', onSelected: () {})],
        ),
      );
      final arrow = find.byIcon(Icons.keyboard_arrow_down_rounded);
      final material = find
          .ancestor(of: arrow, matching: find.byType(Material))
          .first;
      Color? fill() => tester.widget<Material>(material).color;
      Color? icon() => tester.widget<Icon>(arrow).color;

      await tester.pumpWidget(button(true));
      final gesture = await tester.startGesture(tester.getCenter(arrow));
      await tester.pump(const Duration(milliseconds: 120));
      await tester.pump(_frame);
      expect(_scale(tester, material), lessThan(1));
      await gesture.cancel();
      await tester.pumpAndSettle();
      expect(_scale(tester, material), 1);
      final oldFill = fill();
      final oldIcon = icon();
      await tester.pumpWidget(button(false));
      expect(fill(), oldFill);
      expect(icon(), oldIcon);
      await tester.pump(_frame);
      final midFill = fill();
      final midIcon = icon();
      expect(midIcon, tester.widget<Text>(find.text('Resume')).style!.color);
      await tester.pumpAndSettle();
      _between(midFill, oldFill, fill());
      _between(midIcon, oldIcon, icon());
    },
  );

  testWidgets('a newly selected segment fades and scales its checkmark', (
    tester,
  ) async {
    Widget group(int selected, {bool reduced = false}) => _host(
      ConnectedButtonGroup<int>(
        values: const [1, 2],
        labels: const ['A', 'B'],
        selected: selected,
        onSelected: (_) {},
      ),
      reduced: reduced,
    );
    double labelX() => tester.getCenter(find.text('A')).dx;
    await tester.pumpWidget(group(1));
    final selectedX = labelX();
    await tester.pumpWidget(group(2));
    await tester.pump(_frame);
    final duringExit = labelX();
    expect(find.byIcon(Icons.check_rounded), findsNWidgets(2));
    final row = find
        .ancestor(of: find.text('B'), matching: find.byType(Row))
        .first;
    final icon = find.descendant(
      of: row,
      matching: find.byIcon(Icons.check_rounded),
    );
    final fade = find
        .ancestor(of: icon, matching: find.byType(FadeTransition))
        .first;
    final scale = find
        .ancestor(of: icon, matching: find.byType(ScaleTransition))
        .first;
    expect(
      tester.widget<FadeTransition>(fade).opacity.value,
      inExclusiveRange(0, 1),
    );
    expect(
      tester.widget<ScaleTransition>(scale).scale.value,
      inExclusiveRange(0.72, 1),
    );
    await tester.pumpAndSettle();
    expect(duringExit, inExclusiveRange(labelX(), selectedX));
    expect(find.byIcon(Icons.check_rounded), findsOneWidget);
    await tester.pumpWidget(group(1, reduced: true));
    expect(labelX(), closeTo(selectedX, 0.01));
    expect(find.byIcon(Icons.check_rounded), findsOneWidget);
  });

  testWidgets(
    'disabling a split button or emptying items closes its open menu and resets chevron',
    (tester) async {
      Widget button({bool enabled = true, bool hasItems = true}) => _host(
        ExpressiveSplitButton(
          label: 'Resume',
          onPressed: enabled ? () {} : null,
          items: hasItems
              ? [ExpressiveSplitMenuItem(label: 'Restart', onSelected: () {})]
              : const <ExpressiveSplitMenuItem>[],
        ),
      );
      final arrow = find.byIcon(Icons.keyboard_arrow_down_rounded);
      double cosAngle() => tester
          .widget<Transform>(
            find.ancestor(of: arrow, matching: find.byType(Transform)).first,
          )
          .transform
          .entry(0, 0);

      await tester.pumpWidget(button());
      await tester.pumpAndSettle();
      expect(cosAngle(), closeTo(1.0, 1e-6));

      await tester.tap(arrow);
      await tester.pumpAndSettle();
      expect(find.text('Restart'), findsOneWidget);
      expect(cosAngle(), closeTo(-1.0, 1e-6));

      await tester.pumpWidget(button(enabled: false));
      await tester.pumpAndSettle();
      expect(find.text('Restart'), findsNothing);
      expect(cosAngle(), closeTo(1.0, 1e-6));

      await tester.pumpWidget(button());
      await tester.pumpAndSettle();
      await tester.tap(arrow);
      await tester.pumpAndSettle();
      expect(find.text('Restart'), findsOneWidget);
      expect(cosAngle(), closeTo(-1.0, 1e-6));

      await tester.pumpWidget(button(hasItems: false));
      await tester.pumpAndSettle();
      expect(find.text('Restart'), findsNothing);
      expect(cosAngle(), closeTo(1.0, 1e-6));
    },
  );
}
