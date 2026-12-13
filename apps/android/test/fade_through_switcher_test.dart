import 'dart:math' as math;

import 'package:dvda_maker/src/ui/widgets/motion.dart';
import 'package:flutter/foundation.dart'
    show FlutterMemoryAllocations, ObjectCreated, ObjectDisposed, ObjectEvent;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

/// Opacity of the switcher page that holds [label], or null when that page is
/// not in the tree.
double? _pageOpacity(WidgetTester tester, String label) {
  final finder = find.ancestor(
    of: find.text(label),
    matching: find.byType(Opacity),
  );
  if (finder.evaluate().isEmpty) {
    return null;
  }
  return tester.widget<Opacity>(finder.first).opacity;
}

/// Counts how often a page's subtree is created.
class _MountProbe extends StatefulWidget {
  const _MountProbe({required this.label, required this.onMount});

  final String label;
  final VoidCallback onMount;

  @override
  State<_MountProbe> createState() => _MountProbeState();
}

class _MountProbeState extends State<_MountProbe> {
  @override
  void initState() {
    super.initState();
    widget.onMount();
  }

  @override
  Widget build(BuildContext context) => Center(child: Text(widget.label));
}

void main() {
  late StateSetter switchPage;
  var index = 0;

  setUp(() => index = 0);

  Widget page(int i) => KeyedSubtree(
    key: ValueKey<int>(i),
    child: Center(child: Text('page $i')),
  );

  Widget host({bool disableAnimations = false}) => MediaQuery(
    data: MediaQueryData(disableAnimations: disableAnimations),
    child: Directionality(
      textDirection: TextDirection.ltr,
      child: StatefulBuilder(
        builder: (context, setState) {
          switchPage = setState;
          return FadeThroughSwitcher(child: page(index));
        },
      ),
    ),
  );

  testWidgets('the outgoing page fades out instead of popping', (tester) async {
    await tester.pumpWidget(host());
    expect(_pageOpacity(tester, 'page 0'), 1.0);

    switchPage(() => index = 1);
    final samples = <double?>[];
    for (var frame = 0; frame < 24; frame++) {
      await tester.pump(const Duration(milliseconds: 16));
      samples.add(_pageOpacity(tester, 'page 0'));
    }

    // The exit starts with the switch instead of holding the old page at full
    // opacity and dropping it at the end.
    expect(samples[1], isNotNull);
    expect(samples[1]!, lessThan(0.9), reason: samples.toString());

    // It is a fade: several frames land strictly between visible and gone, and
    // no single frame takes most of the opacity away.
    final fading = samples
        .where((value) => value != null && value > 0.02 && value < 0.98)
        .length;
    expect(fading, greaterThanOrEqualTo(4), reason: samples.toString());
    for (var frame = 1; frame < samples.length; frame++) {
      final previous = samples[frame - 1];
      final current = samples[frame];
      if (previous == null || current == null) {
        continue;
      }
      expect(current, lessThanOrEqualTo(previous + 1e-9), reason: 'frame $frame');
      expect(previous - current, lessThan(0.4), reason: 'frame $frame');
    }

    // The old page is only removed once it is transparent.
    final lastVisible = samples.lastIndexWhere((value) => value != null);
    expect(samples[lastVisible]!, lessThanOrEqualTo(0.02));
    expect(find.text('page 0'), findsNothing);
    expect(_pageOpacity(tester, 'page 1'), greaterThan(0.99));
  });

  testWidgets('the hand-off never leaves the screen empty', (tester) async {
    await tester.pumpWidget(host());

    switchPage(() => index = 1);
    var sawBoth = false;
    for (var frame = 0; frame < 30; frame++) {
      await tester.pump(const Duration(milliseconds: 16));
      final outgoing = _pageOpacity(tester, 'page 0');
      final incoming = _pageOpacity(tester, 'page 1');
      if (outgoing != null && incoming != null) {
        sawBoth = true;
        // The incoming page only starts once the outgoing one is almost gone.
        expect(
          outgoing,
          lessThanOrEqualTo(0.65),
          reason: 'frame $frame overlaps a clearly visible outgoing page',
        );
      }
      // Waiting for the outgoing page to turn fully transparent would leave a
      // blank screen behind; one of the two pages always carries it.
      final visible = <double>[?outgoing, ?incoming].reduce(math.max);
      expect(visible, greaterThan(0.1), reason: 'frame $frame is empty');
    }
    expect(sawBoth, isTrue);
    expect(find.text('page 1'), findsOneWidget);
  });

  testWidgets('leaving does not rebuild the outgoing page', (tester) async {
    final mounts = <String, int>{};
    Widget probePage(int i) => KeyedSubtree(
      key: ValueKey<int>(i),
      child: _MountProbe(
        label: 'page $i',
        onMount: () => mounts.update(
          'page $i',
          (value) => value + 1,
          ifAbsent: () => 1,
        ),
      ),
    );
    await tester.pumpWidget(
      MediaQuery(
        data: const MediaQueryData(),
        child: Directionality(
          textDirection: TextDirection.ltr,
          child: StatefulBuilder(
            builder: (context, setState) {
              switchPage = setState;
              return FadeThroughSwitcher(child: probePage(index));
            },
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(mounts['page 0'], 1);

    switchPage(() => index = 1);
    for (var frame = 0; frame < 12; frame++) {
      await tester.pump(const Duration(milliseconds: 16));
    }
    // A page that starts to leave must keep its subtree: rebuilding it would
    // replay its entrance and make the outgoing content jump.
    expect(mounts['page 0'], 1, reason: 'the outgoing page was rebuilt while leaving');

    await tester.pumpAndSettle();
    expect(mounts['page 0'], 1);
    expect(mounts['page 1'], 1);
  });

  testWidgets('a late hand-off advances the incoming page and its groups', (
    tester,
  ) async {
    Widget staggered(int index) => Directionality(
      textDirection: TextDirection.ltr,
      child: FadeThroughSwitcher(
        child: StaggeredEntrance(
          key: ValueKey(index),
          children: [Text('group $index')],
        ),
      ),
    );

    await tester.pumpWidget(staggered(0));
    await tester.pumpAndSettle();
    for (final gap in [50, 190, 400]) {
      await tester.pumpWidget(staggered(gap));
      await tester.pump(Duration(milliseconds: gap));
      final layers = tester.widgetList<Opacity>(
        find.ancestor(
          of: find.text('group $gap'),
          matching: find.byType(Opacity),
        ),
      );
      expect(layers, hasLength(2));
      for (final layer in layers) {
        expect(layer.opacity, greaterThan(0.1), reason: 'gap $gap ms');
      }
      await tester.pumpAndSettle();
    }
  });

  testWidgets('a bounce restarts without remounting its child', (tester) async {
    var mounts = 0;
    Widget bounce(int trigger) => Directionality(
      textDirection: TextDirection.ltr,
      child: SpringBounce(
        trigger: trigger,
        child: _MountProbe(label: 'shape', onMount: () => mounts++),
      ),
    );
    await tester.pumpWidget(bounce(0));
    await tester.pumpAndSettle();
    await tester.pumpWidget(bounce(1));
    expect(mounts, 1);
    expect(
      tester.widget<Transform>(find.byType(Transform)).transform.entry(0, 0),
      lessThan(1),
    );
    await tester.pumpAndSettle();
  });

  testWidgets('rebuilt groups do not accumulate entrance listeners', (
    tester,
  ) async {
    Widget groups(int progress) => Directionality(
      textDirection: TextDirection.ltr,
      child: StaggeredEntrance(children: [Text('$progress%'), const Text('Log')]),
    );
    await tester.pumpWidget(groups(0));
    await tester.pumpAndSettle();
    final clock = tester
        .widget<AnimatedBuilder>(find.byType(AnimatedBuilder).first)
        .animation;
    var balance = 0;
    void count(ObjectEvent event) {
      final animation = event.object;
      if (animation is CurvedAnimation && identical(animation.parent, clock)) {
        if (event is ObjectCreated) balance++;
        if (event is ObjectDisposed) balance--;
      }
    }

    FlutterMemoryAllocations.instance.addListener(count);
    try {
      for (var i = 1; i <= 10; i++) {
        await tester.pumpWidget(groups(i));
      }
      expect(balance, 0);
    } finally {
      FlutterMemoryAllocations.instance.removeListener(count);
    }
  });

  testWidgets('reduced motion swaps pages at once', (tester) async {
    await tester.pumpWidget(host(disableAnimations: true));
    expect(_pageOpacity(tester, 'page 0'), 1.0);

    switchPage(() => index = 1);
    await tester.pump();
    await tester.pump();

    expect(find.text('page 0'), findsNothing);
    expect(_pageOpacity(tester, 'page 1'), 1.0);
  });

  testWidgets('rapid switching settles on the last page', (tester) async {
    await tester.pumpWidget(host());

    for (final next in <int>[1, 2, 3]) {
      switchPage(() => index = next);
      await tester.pump(const Duration(milliseconds: 16));
    }
    await tester.pumpAndSettle();

    expect(find.text('page 0'), findsNothing);
    expect(find.text('page 1'), findsNothing);
    expect(find.text('page 2'), findsNothing);
    expect(_pageOpacity(tester, 'page 3'), 1.0);
  });

  group('FadeThroughSwap', () {
    Widget swapHost({bool disableAnimations = false}) => MediaQuery(
      data: MediaQueryData(disableAnimations: disableAnimations),
      child: Directionality(
        textDirection: TextDirection.ltr,
        child: StatefulBuilder(
          builder: (context, setState) {
            switchPage = setState;
            return FadeThroughSwap(
              animateSize: true,
              child: Text('item $index', key: ValueKey<int>(index)),
            );
          },
        ),
      ),
    );

    testWidgets('interrupting an entrance continues from its visible opacity', (
      tester,
    ) async {
      await tester.pumpWidget(swapHost());
      switchPage(() => index = 1);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 100));
      final partial = _pageOpacity(tester, 'item 1')!;
      expect(partial, inExclusiveRange(0.0, 0.5));
      switchPage(() => index = 2);
      await tester.pump();
      expect(_pageOpacity(tester, 'item 1'), closeTo(partial, 1e-6));
      await tester.pumpAndSettle();
      expect(_pageOpacity(tester, 'item 2'), 1.0);
    });

    testWidgets('outgoing exits completely before incoming enters', (
      tester,
    ) async {
      await tester.pumpWidget(swapHost());
      expect(find.text('item 0'), findsOneWidget);

      switchPage(() => index = 1);
      var sawZeroExit = false;
      var sawOneEnter = false;
      for (var frame = 0; frame < 30; frame++) {
        await tester.pump(const Duration(milliseconds: 16));
        final op0 = _pageOpacity(tester, 'item 0') ?? 0.0;
        final op1 = _pageOpacity(tester, 'item 1') ?? 0.0;
        expect(
          op0 > 0.0 && op1 > 0.0,
          isFalse,
          reason:
              'frame $frame overlapped outgoing ($op0) and incoming ($op1)',
        );
        if (op0 > 0.0) sawZeroExit = true;
        if (op1 > 0.0) sawOneEnter = true;
      }
      expect(sawZeroExit, isTrue);
      expect(sawOneEnter, isTrue);
      await tester.pumpAndSettle();
      expect(find.text('item 1'), findsOneWidget);
      expect(find.text('item 0'), findsNothing);
    });

    testWidgets('rapid mid-exit swap lands cleanly on final child', (
      tester,
    ) async {
      await tester.pumpWidget(swapHost());

      switchPage(() => index = 1);
      await tester.pump(const Duration(milliseconds: 24));
      switchPage(() => index = 2);
      await tester.pump(const Duration(milliseconds: 24));
      switchPage(() => index = 3);
      await tester.pumpAndSettle();

      expect(find.text('item 0'), findsNothing);
      expect(find.text('item 1'), findsNothing);
      expect(find.text('item 2'), findsNothing);
      expect(find.text('item 3'), findsOneWidget);
    });

    testWidgets('reduced motion swaps immediately', (tester) async {
      await tester.pumpWidget(swapHost(disableAnimations: true));
      expect(find.text('item 0'), findsOneWidget);

      switchPage(() => index = 1);
      await tester.pump();

      expect(find.text('item 0'), findsNothing);
      expect(find.text('item 1'), findsOneWidget);
    });

    testWidgets(
      'centered animateSize grows smoothly and keeps exiting child centered',
      (tester) async {
        var expanded = false;
        late StateSetter rebuild;
        await tester.pumpWidget(
          Directionality(
            textDirection: TextDirection.ltr,
            child: Align(
              alignment: Alignment.topCenter,
              child: SizedBox(
                width: 300,
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    StatefulBuilder(
                      builder: (context, setState) {
                        rebuild = setState;
                        return FadeThroughSwap(
                          animateSize: true,
                          clipBehavior: Clip.none,
                          alignment: Alignment.center,
                          enterOffset: Offset.zero,
                          child: expanded
                              ? const Center(
                                  key: ValueKey<String>('progress'),
                                  child: SizedBox.square(
                                    key: ValueKey<String>('ring'),
                                    dimension: 176,
                                  ),
                                )
                              : const Center(
                                  key: ValueKey<String>('idle'),
                                  child: SizedBox.square(
                                    key: ValueKey<String>('badge'),
                                    dimension: 112,
                                  ),
                                ),
                        );
                      },
                    ),
                  ],
                ),
              ),
            ),
          ),
        );
        expect(tester.getSize(find.byType(FadeThroughSwap)).height, 112.0);
        final initialCenterY = tester
            .getCenter(find.byKey(const ValueKey<String>('badge')))
            .dy;

        rebuild(() => expanded = true);
        await tester.pump();
        await tester.pump(const Duration(milliseconds: 32));

        final midHeight = tester.getSize(find.byType(FadeThroughSwap)).height;
        expect(midHeight, greaterThan(112.0));
        expect(midHeight, lessThan(176.0));
        final swapCenterY = tester.getCenter(find.byType(FadeThroughSwap)).dy;
        final badgeCenterY = tester
            .getCenter(find.byKey(const ValueKey<String>('badge')))
            .dy;
        expect((badgeCenterY - swapCenterY).abs(), lessThan(1.0));
        expect(badgeCenterY, greaterThanOrEqualTo(initialCenterY));

        await tester.pumpAndSettle();
        expect(tester.getSize(find.byType(FadeThroughSwap)).height, 176.0);
      },
    );
  });
}
