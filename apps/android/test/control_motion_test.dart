import 'dart:ui' show SemanticsAction;

import 'package:dvda_maker/src/ui/widgets/expressive.dart';
import 'package:dvda_maker/src/ui/widgets/expressive_navigation.dart';
import 'package:dvda_maker/src/ui/widgets/page_header.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  testWidgets('secondary header title stays inside the shrinking sliver', (
    tester,
  ) async {
    final scroll = ScrollController();
    addTearDown(scroll.dispose);
    for (final scale in [1.0, 2.0]) {
      await tester.pumpWidget(
        MaterialApp(
          home: MediaQuery(
            data: MediaQueryData(textScaler: TextScaler.linear(scale)),
            child: CustomScrollView(
              controller: scroll,
              slivers: const [
                PageHeader(
                  leading: BackButton(),
                  background: Colors.white,
                  title: 'Settings',
                ),
                SliverToBoxAdapter(child: SizedBox(height: 1400)),
              ],
            ),
          ),
        ),
      );
      final clip = find
          .descendant(
            of: find.byType(PageHeader),
            matching: find.byType(ClipRect),
          )
          .first;
      for (var pixels = 0.0; pixels <= 120; pixels += 4) {
        scroll.jumpTo(pixels);
        await tester.pump();
        expect(
          tester.getBottomLeft(find.text('Settings')).dy,
          lessThanOrEqualTo(tester.getBottomLeft(clip).dy),
          reason: 'scale $scale, offset $pixels',
        );
      }
    }
  });

  testWidgets('narrow bit-depth options animate row and grid reflow', (
    tester,
  ) async {
    const group = ValueKey('bits');
    Future<void> show({
      required bool mlp,
      bool reduced = false,
      double width = 200,
    }) {
      final options = [16, if (mlp) 20, 24];
      return tester.pumpWidget(
        MaterialApp(
          home: MediaQuery(
            data: MediaQueryData(disableAnimations: reduced),
            child: Center(
              child: SizedBox(
                width: width,
                child: ConnectedButtonGroup<int>(
                  key: group,
                  values: options,
                  labels: [for (final bits in options) '$bits bit'],
                  selected: 24,
                  onSelected: (_) {},
                ),
              ),
            ),
          ),
        ),
      );
    }

    double height() => tester.getSize(find.byKey(group)).height;
    await show(mlp: false);
    expect(height(), 48);
    for (final entering in [true, false]) {
      await show(mlp: entering);
      expect(height(), entering ? 48 : 104);
      await tester.pump(const Duration(milliseconds: 40));
      expect(height(), inExclusiveRange(48, 104));
      expect(find.text('20 bit'), findsOneWidget);
      await tester.pumpAndSettle();
      expect(height(), entering ? 104 : 48);
      expect(find.text('20 bit'), entering ? findsOneWidget : findsNothing);
    }
    await show(mlp: true);
    await show(mlp: false);
    await tester.pumpAndSettle();
    expect(height(), 48);
    await show(mlp: true, reduced: true);
    expect(height(), 104);
    await show(mlp: false, reduced: true);
    expect(height(), 48);
    expect(find.text('20 bit'), findsNothing);

    // 350dp and 320dp phone widths leave 230dp and 200dp inside SettingTile.
    for (final width in [230.0, 420.0]) {
      await show(mlp: true, width: width);
      await tester.pumpAndSettle();
      expect(height(), 48);
      await show(mlp: true);
      await tester.pump(const Duration(milliseconds: 40));
      expect(height(), inExclusiveRange(48, 104));
      await tester.pumpAndSettle();
      expect(height(), 104);
    }
    await show(mlp: true, width: 420);
    await tester.pumpAndSettle();
    await show(mlp: false, width: 420);
    await tester.pump(const Duration(milliseconds: 32));
    expect(find.text('20 bit'), findsOneWidget);
    await show(mlp: false, reduced: true, width: 420);
    expect(find.text('20 bit'), findsNothing);
  });

  testWidgets('touch and semantics each activate a destination once', (
    tester,
  ) async {
    const destinations = [
      ExpressiveDestination(
        label: 'Setup',
        icon: Icons.album,
        selectedIcon: Icons.album,
        enabled: false,
      ),
      ExpressiveDestination(
        label: 'Audio',
        icon: Icons.music_note,
        selectedIcon: Icons.music_note,
      ),
    ];
    var haptics = 0;
    final messenger = tester.binding.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'HapticFeedback.vibrate') haptics++;
      return null;
    });
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );
    var calls = 0;
    void select(int index) {
      expect(index, 1);
      calls++;
      HapticFeedback.selectionClick();
    }

    for (final nav in [
      ExpressiveNavigationBar(
        selectedIndex: 0,
        destinations: destinations,
        onSelected: select,
      ),
      ExpressiveNavigationRail(
        selectedIndex: 0,
        destinations: destinations,
        onSelected: select,
        extended: true,
      ),
    ]) {
      await tester.pumpWidget(MaterialApp(home: Center(child: nav)));
      await tester.pumpAndSettle();
      final disabled = find.semantics.byLabel('Setup').evaluate().single;
      expect(
        disabled.getSemanticsData().hasAction(SemanticsAction.tap),
        isFalse,
      );
      await tester.tap(find.text('Audio'));
      await tester.pumpAndSettle();
      tester.semantics.tap(find.semantics.byLabel('Audio'));
      await tester.pumpAndSettle();
      expect(calls, 2);
      expect(haptics, calls);
      calls = haptics = 0;
    }
  });

  testWidgets('split FAB menu grows and retracts without a width jump', (
    tester,
  ) async {
    Future<void> show(bool split) => tester.pumpWidget(
      MaterialApp(
        home: Center(
          child: ExpressiveFab(
            label: 'Build',
            icon: const Icon(Icons.play_arrow),
            onPressed: () {},
            splitMenuItems: [
              if (split)
                ExpressiveSplitMenuItem(label: 'Restart', onSelected: () {}),
            ],
          ),
        ),
      ),
    );
    double width() => tester.getSize(find.byType(ExpressiveFab)).width;
    await show(false);
    final initial = width();
    for (final opening in [true, false]) {
      await show(opening);
      expect(width(), initial + (opening ? 0 : 50));
      await tester.pump(const Duration(milliseconds: 40));
      expect(width(), inExclusiveRange(initial, initial + 50));
      await tester.pumpAndSettle();
      expect(width(), initial + (opening ? 50 : 0));
      expect(find.byType(MenuAnchor), opening ? findsOneWidget : findsNothing);
    }
  });

  testWidgets('custom actions expose independent semantic tap targets', (
    tester,
  ) async {
    final taps = <String>[];
    final menu = [
      ExpressiveSplitMenuItem(
        label: 'Restart',
        onSelected: () => taps.add('Restart'),
      ),
    ];
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Column(
            children: [
              ConnectedButtonGroup<String>(
                values: const ['16', '24'],
                labels: const ['16 bit', '24 bit'],
                selected: '16',
                onSelected: taps.add,
              ),
              ExpressiveFloatingToolbar(
                actions: [
                  ExpressiveToolbarAction(
                    label: 'Copy',
                    icon: Icons.copy,
                    onPressed: () => taps.add('Copy'),
                  ),
                ],
              ),
              ExpressiveFab(
                label: 'Run',
                showLabel: false,
                icon: const Icon(Icons.play_arrow),
                onPressed: () => taps.add('Run'),
              ),
              ExpressiveSplitButton(
                label: 'Resume',
                onPressed: () => taps.add('Resume'),
                items: menu,
              ),
            ],
          ),
        ),
      ),
    );
    for (final label in ['24 bit', 'Copy', 'Run', 'Resume', 'Show menu']) {
      tester.semantics.tap(find.semantics.byLabel(label));
      await tester.pumpAndSettle();
    }
    expect(taps, ['24', 'Copy', 'Run', 'Resume']);
    expect(find.text('Restart'), findsOneWidget);
    await tester.pumpWidget(
      MaterialApp(
        home: Center(
          child: ExpressiveFab(
            label: 'Continue',
            icon: const Icon(Icons.play_arrow),
            onPressed: () => taps.add('Continue'),
            splitMenuItems: menu,
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    tester.semantics.tap(find.semantics.byLabel('Continue'));
    expect(taps.last, 'Continue');
    tester.semantics.tap(find.semantics.byLabel('Show menu'));
    await tester.pumpAndSettle();
    expect(find.text('Restart'), findsOneWidget);
  });
}
