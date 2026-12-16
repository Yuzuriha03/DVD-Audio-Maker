import 'package:dvda_maker/src/models/app_settings.dart';
import 'package:dvda_maker/src/models/profile_catalog.dart';
import 'package:dvda_maker/src/services/app_controller.dart';
import 'package:dvda_maker/src/services/platform_service.dart';
import 'package:dvda_maker/src/services/settings_store.dart';
import 'package:dvda_maker/src/theme/app_theme.dart';
import 'package:dvda_maker/src/ui/sections/task_section.dart';
import 'package:dvda_maker/src/ui/widgets/expressive.dart';
import 'package:dvda_maker/src/ui/widgets/expressive_navigation.dart';
import 'package:dvda_maker/src/ui/widgets/log_panel.dart';
import 'package:dvda_maker/src/ui/widgets/motion.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'profile_catalog_fixture.dart';

class _Task extends AppController {
  _Task(SettingsStore store)
    : super(
        settings: AppSettings()..language = 'en',
        store: store,
        platform: PlatformService(),
      );

  @override
  TaskPhase phase = TaskPhase.idle;
  @override
  bool get isRunning => phase == TaskPhase.running;
  @override
  String get statusText => phase.name;
  @override
  String progressText = '';
  @override
  String? initError;
  @override
  bool deliveryCleanupPending = false;
  @override
  List<AppDiagnostic> diagnostics = [];
  @override
  String logText = 'All tracks';
  @override
  String problemLogText = 'Bad track';

  @override
  bool get hasLog => logText.isNotEmpty;

  @override
  List<String> logRows({required bool issuesOnly, String query = ''}) {
    final text = issuesOnly ? problemLogText : logText;
    return text.isEmpty ? [] : text.split('\n');
  }
}

Future<_Task> _task() async {
  SharedPreferences.setMockInitialValues(<String, Object>{});
  final controller = _Task(await SettingsStore.open());
  addTearDown(controller.dispose);
  return controller;
}

Widget _section(_Task task, {bool reduced = false}) => MaterialApp(
  theme: AppTheme.light(),
  home: MediaQuery(
    data: MediaQueryData(disableAnimations: reduced),
    child: Scaffold(
      body: SingleChildScrollView(child: TaskSection(controller: task)),
    ),
  ),
);

Widget _panel(String text, {bool issuesOnly = false, bool reduced = false}) =>
    MaterialApp(
      home: Scaffold(
        body: MediaQuery(
          data: MediaQueryData(disableAnimations: reduced),
          child: Align(
            alignment: Alignment.topCenter,
            child: LogPanel(
              view: LogViewData(
                text.trim().isEmpty ? [] : text.trim().split('\n'),
              ),
              emptyLabel: 'Empty',
              issuesOnly: issuesOnly,
            ),
          ),
        ),
      ),
    );

double _opacity(WidgetTester tester, Finder target) => tester
    .widget<Opacity>(
      find.ancestor(of: target, matching: find.byType(Opacity)).first,
    )
    .opacity;

void main() {
  setUpAll(() => ProfileCatalog.install(testCatalog()));

  testWidgets('task notices and diagnostics reveal and remove their gaps', (
    tester,
  ) async {
    final task = await _task();
    await tester.pumpWidget(_section(task));
    await tester.pumpAndSettle();
    final initial = tester.getTopLeft(find.byType(LogPanel)).dy;
    task
      ..deliveryCleanupPending = true
      ..initError = 'Init failed'
      ..diagnostics = const [AppDiagnostic(code: 'A', message: 'Problem')];
    await tester.pumpWidget(_section(task));
    final slots = [
      for (final label in [
        task.strings.cleanupFailedRetained,
        'Init failed',
        task.strings.diagnosticsLabel,
      ])
        find
            .ancestor(
              of: find.text(label),
              matching: find.byType(AnimatedReveal),
            )
            .first,
    ];
    for (final slot in slots) {
      expect(tester.getSize(slot).height, 0);
    }
    expect(tester.getTopLeft(find.byType(LogPanel)).dy, closeTo(initial, .01));
    await tester.pump(const Duration(milliseconds: 32));
    final partial = [for (final slot in slots) tester.getSize(slot).height];
    await tester.pumpAndSettle();
    final full = [for (final slot in slots) tester.getSize(slot).height];
    for (var i = 0; i < slots.length; i++) {
      expect(partial[i], inExclusiveRange(0, full[i]));
    }

    task
      ..deliveryCleanupPending = false
      ..initError = null
      ..diagnostics = [];
    await tester.pumpWidget(_section(task));
    await tester.pump(const Duration(milliseconds: 32));
    for (var i = 0; i < slots.length; i++) {
      expect(tester.getSize(slots[i]).height, inExclusiveRange(0, full[i]));
    }
    await tester.pumpAndSettle();
    expect(find.text('Init failed'), findsNothing);
    expect(find.text(task.strings.diagnosticsLabel), findsNothing);
    expect(tester.getTopLeft(find.byType(LogPanel)).dy, closeTo(initial, .01));
  });

  testWidgets(
    'diagnostic rows animate growth, removal and the former last corners',
    (tester) async {
      final task = await _task();
      const a = AppDiagnostic(code: 'A', message: 'First');
      const b = AppDiagnostic(code: 'B', message: 'Second');
      const c = AppDiagnostic(code: 'C', message: 'Third');

      Future<void> show(
        List<AppDiagnostic> items, {
        bool reduced = false,
      }) async {
        task.diagnostics = items;
        await tester.pumpWidget(_section(task, reduced: reduced));
      }

      final first = find.text('A: First');
      final second = find.text('B: Second');
      final third = find.text('C: Third');
      final group = find.ancestor(
        of: first,
        matching: find.byType(SettingsGroup),
      );
      double height() => tester.getSize(group).height;
      final surface = find
          .ancestor(of: first, matching: find.byType(Material))
          .first;
      double radius() {
        final border =
            tester.widget<Material>(surface).shape! as RoundedRectangleBorder;
        return border.borderRadius.resolve(TextDirection.ltr).bottomLeft.x;
      }

      await show([a]);
      await tester.pumpAndSettle();
      final single = height();
      expect(radius(), SettingsGroup.outerRadius);
      final original = tester.element(surface);
      await show([a, b, c]);
      expect(tester.element(surface), same(original));
      expect(height(), closeTo(single, .01));
      expect(radius(), SettingsGroup.outerRadius);
      await tester.pump(const Duration(milliseconds: 32));
      final growing = height();
      expect(radius(), inExclusiveRange(6.0, 24.0));
      await tester.pumpAndSettle();
      final expanded = height();
      expect(growing, inExclusiveRange(single, expanded));
      expect(radius(), SettingsGroup.innerRadius);

      await show([a]);
      expect(height(), closeTo(expanded, .01));
      await tester.pump(const Duration(milliseconds: 32));
      expect(height(), inExclusiveRange(single, expanded));
      expect(radius(), inExclusiveRange(6.0, 24.0));
      await tester.pumpAndSettle();
      expect(height(), closeTo(single, .01));
      expect(radius(), SettingsGroup.outerRadius);

      await show([a, b]);
      await tester.pump(const Duration(milliseconds: 32));
      final interrupted = height();
      await show([a]);
      expect(height(), closeTo(interrupted, .01));
      await tester.pump(const Duration(milliseconds: 16));
      await show([a, c]);
      await tester.pumpAndSettle();
      expect(second, findsNothing);
      expect(third, findsOneWidget);

      await show([a, b]);
      await tester.pump(const Duration(milliseconds: 32));
      expect(_opacity(tester, third), inExclusiveRange(0, 1));
      await tester.pumpAndSettle();
      expect(second, findsOneWidget);
      expect(third, findsNothing);

      await show([a], reduced: true);
      expect(height(), closeTo(single, .01));
      expect(radius(), SettingsGroup.outerRadius);
      await show([a, b, c], reduced: true);
      expect(height(), closeTo(expanded, .01));
      expect(radius(), SettingsGroup.innerRadius);
      await show([], reduced: true);
      expect(first, findsNothing);
      expect(find.text(task.strings.diagnosticsLabel), findsNothing);
    },
  );

  testWidgets('status and detail ink move with the task surface', (
    tester,
  ) async {
    final task = await _task()
      ..progressText = 'Detail';
    await tester.pumpWidget(_section(task));
    await tester.pumpAndSettle();
    final hero = find.byType(TaskStatusHero);
    Color fill() =>
        (tester
                    .widget<Container>(
                      find
                          .descendant(
                            of: hero,
                            matching: find.byType(Container),
                          )
                          .first,
                    )
                    .decoration!
                as BoxDecoration)
            .color!;
    Color ink(String text) =>
        DefaultTextStyle.of(tester.element(find.text(text))).style.color!;
    final oldFill = fill();
    final oldInk = ink('idle');
    final scheme = Theme.of(tester.element(hero)).colorScheme;
    task.phase = TaskPhase.failure;
    await tester.pumpWidget(_section(task));
    expect(fill(), oldFill);
    expect(ink('idle'), oldInk);
    await tester.pump(const Duration(milliseconds: 24));
    final t = SpringCurve.defaultEffects.transform(
      24000 / SpringCurve.defaultEffects.duration.inMicroseconds,
    );
    expect(
      fill().toARGB32(),
      Color.lerp(oldFill, scheme.errorContainer, t)!.toARGB32(),
    );
    final expected = Color.lerp(oldInk, scheme.onErrorContainer, t)!;
    expect(ink('Detail').toARGB32(), expected.withAlpha(210).toARGB32());
    await tester.pumpAndSettle();
    expect(ink('failure').toARGB32(), scheme.onErrorContainer.toARGB32());
  });

  testWidgets('detail stages fade once and changing counters stay readable', (
    tester,
  ) async {
    final task = await _task()
      ..phase = TaskPhase.running
      ..progressText = 'Writing ISO 1/3';
    await tester.pumpWidget(_section(task));
    await tester.pump(const Duration(seconds: 2));
    task.progressText = 'Writing ISO 2/3';
    await tester.pumpWidget(_section(task));
    expect(find.text('Writing ISO 1/3'), findsNothing);
    expect(_opacity(tester, find.text(task.progressText)), 1);
    task.progressText = 'Verifying ISO 2/3';
    await tester.pumpWidget(_section(task));
    await tester.pump(const Duration(milliseconds: 24));
    expect(
      _opacity(tester, find.text('Writing ISO 2/3')),
      inExclusiveRange(0, 1),
    );
    await tester.pump(const Duration(seconds: 1));
    expect(_opacity(tester, find.text(task.progressText)), 1);
  });

  final longLog = List.generate(60, (i) => 'Track $i').join('\n');

  testWidgets(
    'log empty and filtered states animate, with independent viewports',
    (tester) async {
      double height() => tester.getSize(find.byType(LogPanel)).height;
      await tester.pumpWidget(_panel(''));
      final emptyHeight = height();
      await tester.pumpWidget(_panel(longLog));
      await tester.pump(const Duration(milliseconds: 40));
      expect(height(), inExclusiveRange(emptyHeight, 320));
      expect(_opacity(tester, find.text('Empty')), inExclusiveRange(0, 1));
      await tester.pumpAndSettle();
      expect(height(), 320);

      await tester.pumpWidget(_panel('One warning', issuesOnly: true));
      await tester.pump(const Duration(milliseconds: 24));
      final controls = tester
          .widgetList<ListView>(find.byType(ListView))
          .map((view) => view.controller!)
          .toSet();
      expect(controls, hasLength(2));
      for (final control in controls) {
        expect(control.positions, hasLength(1));
      }
      expect(height(), inExclusiveRange(emptyHeight, 320));
      await tester.pumpWidget(_panel(longLog));
      await tester.pumpWidget(_panel('', issuesOnly: true));
      await tester.pumpAndSettle();
      expect(height(), emptyHeight);
      expect(find.byType(ListView), findsNothing);
      expect(find.text('Empty'), findsOneWidget);
      await tester.pumpWidget(_panel(longLog, reduced: true));
      expect(height(), 320);
      expect(find.text('Empty'), findsNothing);
      await tester.pumpWidget(_panel('', issuesOnly: true, reduced: true));
      expect(height(), emptyHeight);
      expect(find.byType(ListView), findsNothing);
    },
  );

  testWidgets(
    'append keeps the viewport, follows the tail and respects scrollback',
    (tester) async {
      await tester.pumpWidget(_panel(longLog));
      await tester.pumpAndSettle();
      final list = find.byType(ListView);
      final scroll = tester.widget<ListView>(list).controller!;
      expect(scroll.position.extentAfter, 0);
      await tester.pumpWidget(_panel('$longLog\nLast'));
      expect(_opacity(tester, list), 1);
      expect(tester.widget<ListView>(list).controller, same(scroll));
      await tester.pumpAndSettle();
      expect(scroll.position.extentAfter, 0);
      scroll.jumpTo(40);
      await tester.pumpAndSettle();
      await tester.pumpWidget(_panel('$longLog\nLast\nNext'));
      await tester.pumpAndSettle();
      expect(scroll.offset, 40);
      await tester.pumpWidget(_panel('Replacement'));
      await tester.pumpAndSettle();
      expect(find.text('Replacement'), findsOneWidget);
    },
  );

  testWidgets(
    'log follows the last line when the viewport narrows and rows wrap',
    (tester) async {
      final rows = List.generate(80, (i) => 'Track $i ${'audio ' * 6}');
      await tester.pumpWidget(_panel(rows.join('\n')));
      await tester.pumpAndSettle();
      final scroll = tester.widget<ListView>(find.byType(ListView)).controller!;
      expect(scroll.position.extentAfter, 0);

      await tester.binding.setSurfaceSize(const Size(320, 600));
      addTearDown(() => tester.binding.setSurfaceSize(null));
      await tester.pumpAndSettle();
      expect(scroll.position.extentAfter, 0);
      rows.add('Last');
      await tester.pumpWidget(_panel(rows.join('\n')));
      await tester.pumpAndSettle();
      expect(scroll.position.extentAfter, 0);
      expect(find.text('Last'), findsOneWidget);

      scroll.jumpTo(40);
      await tester.binding.setSurfaceSize(const Size(600, 600));
      await tester.pumpAndSettle();
      rows.add('Next');
      await tester.pumpWidget(_panel(rows.join('\n')));
      await tester.pumpAndSettle();
      expect(scroll.offset, 40);

      scroll.jumpTo(scroll.position.maxScrollExtent);
      rows.addAll(List.filled(40, 'long message ' * 10));
      await tester.pumpWidget(_panel(rows.join('\n')));
      await tester.pumpAndSettle();
      expect(scroll.position.extentAfter, 0);
    },
  );

  testWidgets('full-screen toolbar enters once above the live filtered log', (
    tester,
  ) async {
    final task = await _task();
    await tester.pumpWidget(_section(task));
    await tester.pumpAndSettle();
    final open = find.byTooltip(task.strings.logFullscreen);
    await tester.ensureVisible(open);
    await tester.pumpAndSettle();
    await tester.tap(open);
    await tester.pump();
    await tester.pump();
    final route =
        ModalRoute.of(tester.element(find.byType(LogViewerPage)))!
            as MaterialPageRoute<void>;
    expect(route.allowSnapshotting, isFalse);
    final toolbar = find.byType(ExpressiveFloatingToolbar);
    double toolbarOffset() => tester
        .widget<Transform>(
          find.ancestor(of: toolbar, matching: find.byType(Transform)).first,
        )
        .transform
        .entry(1, 3);
    expect(_opacity(tester, toolbar), 0);
    final initialOffset = toolbarOffset();
    expect(initialOffset, greaterThan(0));
    await tester.pump(const Duration(milliseconds: 32));
    expect(_opacity(tester, toolbar), inExclusiveRange(0, 1));
    expect(toolbarOffset(), inExclusiveRange(0, initialOffset));
    await tester.pumpAndSettle();
    expect(toolbarOffset(), 0);
    final height = tester.getSize(find.byType(LogPanel)).height;
    await tester.tap(find.byTooltip(task.strings.onlyIssues));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 24));
    expect(_opacity(tester, toolbar), 1);
    expect(_opacity(tester, find.byType(ListView)), inExclusiveRange(0, 1));
    expect(tester.getSize(find.byType(LogPanel)).height, height);
    await tester.pumpAndSettle();
    expect(find.text('Bad track'), findsOneWidget);
    expect(find.text('All tracks'), findsNothing);
  });
}
