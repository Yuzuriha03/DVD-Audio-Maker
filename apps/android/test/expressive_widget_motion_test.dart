import 'package:dvda_maker/src/models/app_settings.dart';
import 'package:dvda_maker/src/models/profile_catalog.dart';
import 'package:dvda_maker/src/services/app_controller.dart';
import 'package:dvda_maker/src/services/platform_service.dart';
import 'package:dvda_maker/src/services/settings_store.dart';
import 'package:dvda_maker/src/theme/app_theme.dart';
import 'package:dvda_maker/src/ui/sections/basics_section.dart';
import 'package:dvda_maker/src/ui/widgets/common.dart';
import 'package:dvda_maker/src/ui/widgets/expressive.dart';
import 'package:dvda_maker/src/ui/widgets/expressive_navigation.dart';
import 'package:dvda_maker/src/ui/widgets/motion.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'profile_catalog_fixture.dart';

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
  setUpAll(() => ProfileCatalog.install(testCatalog()));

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

  testWidgets(
    'split button menu animates open/close, reopens mid-close, and honors reduced motion',
    (tester) async {
      Widget button({bool reduced = false}) => _host(
        ExpressiveSplitButton(
          label: 'Resume',
          onPressed: () {},
          items: [ExpressiveSplitMenuItem(label: 'Restart', onSelected: () {})],
        ),
        reduced: reduced,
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

      await tester.pumpWidget(button(reduced: true));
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
    'SpringBounce honors delay and ChoiceCard/SettingTile/StatBlock skip unrequested mount bounces',
    (tester) async {
      Widget choiceHost({required bool selected, int pulse = 0}) => _host(
        ChoiceCard(
          title: 'LPCM',
          description: 'Uncompressed',
          icon: Icons.album,
          selected: selected,
          highlightPulse: pulse,
          highlightDelay: const Duration(milliseconds: 220),
          onSelected: () {},
        ),
      );

      await tester.pumpWidget(choiceHost(selected: false));
      expect(_scale(tester, find.byType(ShapeIcon)), closeTo(1.0, 1e-6));
      await tester.pumpAndSettle();

      await tester.pumpWidget(choiceHost(selected: true));
      expect(_scale(tester, find.byType(ShapeIcon)), closeTo(0.82, 1e-6));
      await tester.pumpAndSettle();
      expect(_scale(tester, find.byType(ShapeIcon)), closeTo(1.0, 1e-6));

      await tester.pumpWidget(const SizedBox.shrink());
      await tester.pumpWidget(choiceHost(selected: true, pulse: 1));
      expect(_scale(tester, find.byType(ShapeIcon)), closeTo(1.0, 1e-6));
      await tester.pump(const Duration(milliseconds: 150));
      expect(_scale(tester, find.byType(ShapeIcon)), closeTo(1.0, 1e-6));
      await tester.pump(const Duration(milliseconds: 80));
      expect(_scale(tester, find.byType(ShapeIcon)), lessThan(1.0));
      await tester.pumpAndSettle();
      expect(_scale(tester, find.byType(ShapeIcon)), closeTo(1.0, 1e-6));

      await tester.pumpWidget(
        _host(
          const SettingTile(
            title: 'Sample rate',
            icon: Icons.speed_rounded,
            highlightPulse: 1,
            highlightDelay: Duration(milliseconds: 220),
          ),
        ),
      );
      expect(_scale(tester, find.byType(ShapeIcon)), closeTo(1.0, 1e-6));
      await tester.pump(const Duration(milliseconds: 150));
      expect(_scale(tester, find.byType(ShapeIcon)), closeTo(1.0, 1e-6));
      await tester.pump(const Duration(milliseconds: 80));
      expect(_scale(tester, find.byType(ShapeIcon)), lessThan(1.0));
      await tester.pumpAndSettle();

      Widget statHost(int count) => _host(
        StatBlock(
          icon: Icons.warning,
          label: 'Notices',
          value: '$count',
          highlight: true,
        ),
      );
      await tester.pumpWidget(statHost(3));
      expect(_scale(tester, find.text('3')), closeTo(1.0, 1e-6));
      await tester.pumpWidget(statHost(4));
      expect(_scale(tester, find.text('4')), closeTo(0.90, 1e-6));
      await tester.pumpAndSettle();
      expect(_scale(tester, find.text('4')), closeTo(1.0, 1e-6));
    },
  );

  test(
    'AppTheme uses InkRipple, transparent highlightColor and M3 state layers',
    () {
      for (final theme in <ThemeData>[AppTheme.light(), AppTheme.dark()]) {
        expect(theme.splashFactory, InkRipple.splashFactory);
        expect(theme.highlightColor, Colors.transparent);
        expect(theme.splashColor, theme.colorScheme.onSurface.withAlpha(26));
        expect(theme.hoverColor, theme.colorScheme.onSurface.withAlpha(20));
        expect(theme.focusColor, theme.colorScheme.onSurface.withAlpha(26));
      }
    },
  );

  testWidgets(
    'AnimatedTones defaults to fastEffects and honors explicit defaultEffects for containers',
    (tester) async {
      Widget sample(Color bg, {SpringCurve? spring}) => _host(
        AnimatedTones(
          background: bg,
          foreground: Colors.white,
          spring: spring,
          builder: (context, fill, _) => ColoredBox(color: fill),
        ),
      );

      Color currentColor() =>
          tester.widget<ColoredBox>(find.byType(ColoredBox).last).color;

      await tester.pumpWidget(sample(Colors.black));
      await tester.pumpWidget(sample(Colors.white));
      await tester.pump(const Duration(milliseconds: 24));
      final fastT = SpringCurve.fastEffects.transform(
        24000 / SpringCurve.fastEffects.duration.inMicroseconds,
      );
      expect(
        currentColor().toARGB32(),
        Color.lerp(Colors.black, Colors.white, fastT)!.toARGB32(),
      );
      await tester.pumpAndSettle();

      await tester.pumpWidget(const SizedBox.shrink());
      await tester.pumpWidget(
        sample(Colors.black, spring: SpringCurve.defaultEffects),
      );
      await tester.pumpWidget(
        sample(Colors.white, spring: SpringCurve.defaultEffects),
      );
      await tester.pump(const Duration(milliseconds: 24));
      final defaultT = SpringCurve.defaultEffects.transform(
        24000 / SpringCurve.defaultEffects.duration.inMicroseconds,
      );
      expect(
        currentColor().toARGB32(),
        Color.lerp(Colors.black, Colors.white, defaultT)!.toARGB32(),
      );
      await tester.pumpAndSettle();
    },
  );

  testWidgets(
    'custom expressive buttons disable slow InkHighlight and use fastEffects',
    (tester) async {
      await tester.pumpWidget(
        _host(
          SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                ConnectedButtonGroup<String>(
                  values: const <String>['a', 'b'],
                  labels: const <String>['Alpha', 'Beta'],
                  selected: 'a',
                  onSelected: (_) {},
                ),
                const SizedBox(height: 8),
                ChoiceCard(
                  title: 'PCM',
                  description: 'Lossless',
                  icon: Icons.album,
                  selected: false,
                  onSelected: () {},
                ),
                const SizedBox(height: 8),
                SettingTile(title: 'Action', icon: Icons.tune, onTap: () {}),
                const SizedBox(height: 8),
                ExpressiveSplitButton(
                  label: 'Run',
                  onPressed: () {},
                  items: <ExpressiveSplitMenuItem>[
                    ExpressiveSplitMenuItem(
                      label: 'Restart',
                      onSelected: () {},
                    ),
                  ],
                ),
                const SizedBox(height: 8),
                ExpressiveFloatingToolbar(
                  actions: <ExpressiveToolbarAction>[
                    ExpressiveToolbarAction(
                      icon: Icons.filter_list,
                      label: 'Filter',
                      selected: true,
                      onPressed: () {},
                    ),
                  ],
                ),
                const SizedBox(height: 8),
                ExpressiveFab(
                  icon: const Icon(Icons.play_arrow_rounded),
                  label: 'Build',
                  onPressed: () {},
                  splitMenuItems: <ExpressiveSplitMenuItem>[
                    ExpressiveSplitMenuItem(
                      label: 'Restart',
                      onSelected: () {},
                    ),
                  ],
                ),
                const SizedBox(height: 8),
                ExpressiveNavigationBar(
                  selectedIndex: 0,
                  onSelected: (_) {},
                  destinations: const <ExpressiveDestination>[
                    ExpressiveDestination(
                      icon: Icons.home_outlined,
                      selectedIcon: Icons.home,
                      label: 'Home',
                    ),
                    ExpressiveDestination(
                      icon: Icons.tune_outlined,
                      selectedIcon: Icons.tune,
                      label: 'Audio',
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      final inkWells = tester.widgetList<InkWell>(find.byType(InkWell));
      expect(inkWells.length, greaterThanOrEqualTo(7));
      for (final inkWell in inkWells) {
        expect(inkWell.highlightColor, Colors.transparent);
      }
      final navResponses = tester.widgetList<InkResponse>(
        find.descendant(
          of: find.byType(ExpressiveNavigationBar),
          matching: find.byType(InkResponse),
        ),
      );
      expect(navResponses.length, 2);
      for (final response in navResponses) {
        expect(response.highlightColor, Colors.transparent);
      }

      // ConnectedButtonGroup segments animate color on fastEffects, not defaultEffects.
      final segmentTones = tester.widgetList<AnimatedTones>(
        find.descendant(
          of: find.byType(ConnectedButtonGroup<String>),
          matching: find.byType(AnimatedTones),
        ),
      );
      for (final tones in segmentTones) {
        expect(tones.spring, isNull);
      }
    },
  );

  testWidgets(
    'SettingTextField places its label cleanly above the filled input box',
    (tester) async {
      await tester.pumpWidget(
        MaterialApp(
          theme: AppTheme.light(),
          home: Scaffold(
            body: Center(
              child: SizedBox(
                width: 360,
                child: SettingTextField(
                  label: 'Custom capacity (bytes)',
                  value: '4700000000',
                  onChanged: (_) {},
                ),
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      final wrapperRect = tester.getRect(find.byType(SettingTextField));
      final labelRect = tester.getRect(find.text('Custom capacity (bytes)'));
      final fieldRect = tester.getRect(find.byType(TextField));
      final field = tester.widget<TextField>(find.byType(TextField));

      expect(field.decoration?.labelText, isNull);
      expect(labelRect.top, greaterThanOrEqualTo(wrapperRect.top));
      expect(labelRect.bottom, lessThanOrEqualTo(fieldRect.top));
      expect(find.bySemanticsLabel('Custom capacity (bytes)'), findsOneWidget);
    },
  );

  testWidgets(
    'multi-row and single-column ConnectedButtonGroup animate corners, press flex, and alone squish',
    (tester) async {
      const rateValues = <String>[
        '44100',
        '48000',
        '88200',
        '96000',
        '176400',
        '192000',
      ];
      const rateLabels = <String>[
        '44.1 kHz',
        '48 kHz',
        '88.2 kHz',
        '96 kHz',
        '176.4 kHz',
        '192 kHz',
      ];
      Widget rateGroup(String selected, {bool reduced = false}) => _host(
        ConnectedButtonGroup<String>(
          key: const ValueKey('rate-grid'),
          values: rateValues,
          labels: rateLabels,
          selected: selected,
          minSegmentWidth: 84,
          onSelected: (_) {},
        ),
        width: 300,
        reduced: reduced,
      );

      BorderRadius radiusOf(String label) {
        final material = tester.widget<Material>(
          find
              .ancestor(of: find.text(label), matching: find.byType(Material))
              .first,
        );
        return (material.shape! as RoundedRectangleBorder).borderRadius.resolve(
          TextDirection.ltr,
        );
      }

      double widthOf(String label) => tester
          .getSize(
            find
                .ancestor(of: find.text(label), matching: find.byType(Material))
                .first,
          )
          .width;

      await tester.pumpWidget(rateGroup('96000'));
      await tester.pumpAndSettle();

      // 300dp with 84dp minSegmentWidth lays out 2 connected rows of 3.
      expect(radiusOf('44.1 kHz').topLeft.x, closeTo(24.0, 1e-6));
      expect(radiusOf('44.1 kHz').topRight.x, closeTo(8.0, 1e-6));
      expect(radiusOf('48 kHz').topLeft.x, closeTo(8.0, 1e-6));
      expect(radiusOf('48 kHz').topRight.x, closeTo(8.0, 1e-6));
      expect(radiusOf('88.2 kHz').topLeft.x, closeTo(8.0, 1e-6));
      expect(radiusOf('88.2 kHz').topRight.x, closeTo(24.0, 1e-6));
      expect(radiusOf('96 kHz').topRight.x, closeTo(24.0, 1e-6));

      await tester.pumpWidget(rateGroup('48000'));
      await tester.pump(_frame);
      expect(radiusOf('48 kHz').topLeft.x, inExclusiveRange(8.0, 24.0));
      expect(radiusOf('48 kHz').topRight.x, inExclusiveRange(8.0, 24.0));
      expect(radiusOf('96 kHz').topRight.x, inExclusiveRange(8.0, 24.0));

      await tester.pumpAndSettle();
      expect(radiusOf('48 kHz').topLeft.x, closeTo(24.0, 1e-6));
      expect(radiusOf('48 kHz').topRight.x, closeTo(24.0, 1e-6));
      expect(radiusOf('96 kHz').topLeft.x, closeTo(24.0, 1e-6));
      expect(radiusOf('96 kHz').topRight.x, closeTo(8.0, 1e-6));

      // Holding an item widens it and squeezes only same-row neighbors.
      final restPressed = widthOf('88.2 kHz');
      final restSibling = widthOf('48 kHz');
      final restOtherRow = widthOf('96 kHz');
      final holdUnselected = await tester.startGesture(
        tester.getCenter(find.text('88.2 kHz')),
      );
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 64));
      expect(widthOf('88.2 kHz'), greaterThan(restPressed));
      expect(widthOf('48 kHz'), lessThan(restSibling));
      expect(widthOf('96 kHz'), closeTo(restOtherRow, 1e-6));
      await holdUnselected.cancel();
      await tester.pumpAndSettle();
      expect(widthOf('88.2 kHz'), closeTo(restPressed, 1e-6));
      expect(widthOf('48 kHz'), closeTo(restSibling, 1e-6));
      expect(widthOf('96 kHz'), closeTo(restOtherRow, 1e-6));

      // Holding an already-selected segment still tightens its corners.
      final holdSelected = await tester.startGesture(
        tester.getCenter(find.text('48 kHz')),
      );
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 64));
      expect(radiusOf('48 kHz').topLeft.x, lessThan(24.0));
      expect(radiusOf('48 kHz').topRight.x, lessThan(24.0));
      await holdSelected.cancel();
      await tester.pumpAndSettle();
      expect(radiusOf('48 kHz').topLeft.x, closeTo(24.0, 1e-6));
      expect(radiusOf('48 kHz').topRight.x, closeTo(24.0, 1e-6));

      // Reduced motion snaps grid selection corners and skips press flex.
      await tester.pumpWidget(rateGroup('48000', reduced: true));
      await tester.pumpAndSettle();
      await tester.pumpWidget(rateGroup('96000', reduced: true));
      expect(radiusOf('96 kHz').topRight.x, closeTo(24.0, 1e-6));
      expect(radiusOf('48 kHz').topRight.x, closeTo(8.0, 1e-6));
      final restReducedPressed = widthOf('88.2 kHz');
      final restReducedSibling = widthOf('96 kHz');
      final holdReduced = await tester.startGesture(
        tester.getCenter(find.text('88.2 kHz')),
      );
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 64));
      expect(widthOf('88.2 kHz'), closeTo(restReducedPressed, 1e-6));
      expect(widthOf('96 kHz'), closeTo(restReducedSibling, 1e-6));
      await holdReduced.cancel();

      // Single-column (alone) layout morphs 12 -> 24 and squishes on press.
      Widget singleColumn(String selected, {bool reduced = false}) => _host(
        ConnectedButtonGroup<String>(
          key: const ValueKey('rate-single'),
          values: const <String>['44100', '48000'],
          labels: const <String>['44.1', '48'],
          selected: selected,
          minSegmentWidth: 84,
          onSelected: (_) {},
        ),
        width: 100,
        reduced: reduced,
      );

      await tester.pumpWidget(singleColumn('48000'));
      await tester.pumpAndSettle();
      expect(radiusOf('44.1').topLeft.x, closeTo(12.0, 1e-6));
      expect(radiusOf('48').topLeft.x, closeTo(24.0, 1e-6));

      await tester.pumpWidget(singleColumn('44100'));
      await tester.pump(_frame);
      expect(radiusOf('44.1').topLeft.x, inExclusiveRange(12.0, 24.0));
      await tester.pumpAndSettle();
      expect(radiusOf('44.1').topLeft.x, closeTo(24.0, 1e-6));
      expect(radiusOf('48').topLeft.x, closeTo(12.0, 1e-6));

      final holdAlone = await tester.startGesture(
        tester.getCenter(find.text('48')),
      );
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 64));
      expect(_scale(tester, find.text('48')), lessThan(1.0));
      expect(radiusOf('48').topLeft.x, lessThan(12.0));
      await holdAlone.cancel();
      await tester.pumpAndSettle();
      expect(_scale(tester, find.text('48')), closeTo(1.0, 1e-6));
      expect(radiusOf('48').topLeft.x, closeTo(12.0, 1e-6));

      await tester.pumpWidget(singleColumn('44100', reduced: true));
      await tester.pumpAndSettle();
      final holdAloneReduced = await tester.startGesture(
        tester.getCenter(find.text('48')),
      );
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 64));
      expect(_scale(tester, find.text('48')), closeTo(1.0, 1e-6));
      await holdAloneReduced.cancel();
    },
  );

  testWidgets(
    'ReadinessCard chips squish and morph on press including the 48dp hit margin and match foreground ripple',
    (tester) async {
      SharedPreferences.setMockInitialValues(<String, Object>{});
      final store = await SettingsStore.open();
      final controller = AppController(
        settings: AppSettings()
          ..language = 'en'
          ..sampleRate = '32000',
        store: store,
        platform: PlatformService(),
        bridgeInit: () async {},
        bridgeIssueMessage: (_, code) => code,
      );
      addTearDown(controller.dispose);

      final theme = AppTheme.light();
      final scheme = theme.colorScheme;
      final jumped = <ReadinessTarget>[];

      await tester.pumpWidget(
        MaterialApp(
          theme: theme,
          home: Scaffold(
            body: SingleChildScrollView(
              child: ReadinessCard(
                controller: controller,
                onSelectTarget: jumped.add,
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      final rateChip = find.byKey(const ValueKey('readiness-chip-sampleRate'));
      final modeChip = find.byKey(const ValueKey('readiness-chip-audioMode'));
      expect(
        tester.widget<InkWell>(rateChip).splashColor,
        scheme.onErrorContainer.withAlpha(26),
      );

      double chipRadius(Finder chip) {
        final material = tester.widget<Material>(
          find.ancestor(of: chip, matching: find.byType(Material)).first,
        );
        return (material.borderRadius! as BorderRadius).topLeft.x;
      }

      double chipScale(Finder chip) => _scale(
        tester,
        find.descendant(of: chip, matching: find.byType(Text)),
      );

      expect(chipScale(rateChip), closeTo(1.0, 1e-6));
      expect(chipRadius(rateChip), closeTo(18.0, 1e-6));

      final pressPill = await tester.startGesture(tester.getCenter(rateChip));
      await tester.pump(const Duration(milliseconds: 120));
      await tester.pump(_frame);
      expect(chipScale(rateChip), lessThan(1.0));
      expect(chipRadius(rateChip), lessThan(18.0));
      await pressPill.cancel();
      await tester.pumpAndSettle();
      expect(chipScale(rateChip), closeTo(1.0, 1e-6));
      expect(chipRadius(rateChip), closeTo(18.0, 1e-6));

      // Pressing within the 48dp hit margin outside the visual pill also animates.
      final boxRect = tester.getRect(
        find
            .ancestor(of: modeChip, matching: find.byType(GestureDetector))
            .first,
      );
      final pillRect = tester.getRect(modeChip);
      final marginPoint = Offset(pillRect.center.dx, boxRect.top + 2);
      expect(marginPoint.dy, lessThan(pillRect.top));

      final pressMargin = await tester.startGesture(marginPoint);
      await tester.pump(const Duration(milliseconds: 120));
      await tester.pump(_frame);
      expect(chipScale(modeChip), lessThan(1.0));
      expect(chipRadius(modeChip), lessThan(18.0));
      await pressMargin.up();
      await tester.pumpAndSettle();
      expect(chipScale(modeChip), closeTo(1.0, 1e-6));
      expect(chipRadius(modeChip), closeTo(18.0, 1e-6));
      expect(jumped, <ReadinessTarget>[ReadinessTarget.audioMode]);
    },
  );

  testWidgets(
    'ExpressiveFab rail label drives the primary FAB press squish and corner morph',
    (tester) async {
      var taps = 0;
      await tester.pumpWidget(
        _host(
          ExpressiveFab(
            icon: const Icon(Icons.play_arrow_rounded),
            label: 'Build',
            rail: true,
            extended: false,
            onPressed: () => taps++,
          ),
        ),
      );
      await tester.pumpAndSettle();

      final fabSurface = find
          .descendant(
            of: find.byType(ExpressiveFab),
            matching: find.byType(Material),
          )
          .first;
      double fabRadius() =>
          (tester.widget<Material>(fabSurface).shape! as RoundedRectangleBorder)
              .borderRadius
              .resolve(TextDirection.ltr)
              .topLeft
              .x;

      expect(_scale(tester, fabSurface), closeTo(1.0, 1e-6));
      expect(fabRadius(), closeTo(20.0, 1e-6));

      final label = find.text('Build');
      final pressLabel = await tester.startGesture(tester.getCenter(label));
      await tester.pump(const Duration(milliseconds: 120));
      await tester.pump(_frame);
      expect(_scale(tester, fabSurface), lessThan(1.0));
      expect(fabRadius(), lessThan(20.0));

      await pressLabel.cancel();
      await tester.pumpAndSettle();
      expect(_scale(tester, fabSurface), closeTo(1.0, 1e-6));
      expect(fabRadius(), closeTo(20.0, 1e-6));
      expect(taps, 0);

      await tester.tap(label);
      await tester.pumpAndSettle();
      expect(taps, 1);
    },
  );
}
