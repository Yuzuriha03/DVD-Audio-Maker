import 'dart:math' as math;

import 'package:flutter/physics.dart' show SpringSimulation;
import 'package:flutter/rendering.dart' show OverflowBoxFit;
import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../theme/app_theme.dart';

/// Whether the platform asked to remove animations (accessibility setting).
bool reduceMotion(BuildContext context) =>
    MediaQuery.maybeDisableAnimationsOf(context) ?? false;

/// The spring's natural length, or zero when motion is reduced.
Duration springDuration(BuildContext context, SpringCurve spring) =>
    reduceMotion(context) ? Duration.zero : spring.duration;

/// Keep Material's focus, safe area, barrier and result handling.
Future<T?> showExpressiveDialog<T>({
  required BuildContext context,
  required WidgetBuilder builder,
  bool barrierDismissible = true,
}) {
  final navigator = Navigator.of(context, rootNavigator: true);
  return navigator.push<T>(
    _ExpressiveDialogRoute<T>(
      context: context,
      builder: builder,
      barrierDismissible: barrierDismissible,
      themes: InheritedTheme.capture(from: context, to: navigator.context),
      reduced: reduceMotion(context),
    ),
  );
}

class _ExpressiveDialogRoute<T> extends DialogRoute<T> {
  _ExpressiveDialogRoute({
    required super.context,
    required super.builder,
    required super.barrierDismissible,
    required super.themes,
    required this.reduced,
  }) : super(
         traversalEdgeBehavior: TraversalEdgeBehavior.closedLoop,
         barrierColor:
             DialogTheme.of(context).barrierColor ??
             Theme.of(context).dialogTheme.barrierColor ??
             Theme.of(context).colorScheme.scrim.withValues(alpha: 0.32),
         animationStyle: reduced
             ? AnimationStyle.noAnimation
             : AnimationStyle(
                 duration: SpringCurve.fastSpatial.duration,
                 curve: SpringCurve.fastEffects,
                 reverseCurve: SpringCurve.fastEffects.flipped,
               ),
       );

  final bool reduced;

  // DialogRoute only reads AnimationStyle.duration for both directions.
  @override
  Duration get reverseTransitionDuration =>
      reduced ? Duration.zero : SpringCurve.fastEffects.duration;

  // A quick dismissal can interrupt the entry spring at any scale, including
  // its overshoot. Ease directly from the visible pose to the exit size.
  double? _exitStart;
  late final _scale = Animation<double>.fromValueListenable(
    animation!,
    transformer: (t) {
      final start = _exitStart;
      final amount = start == null
          ? SpringCurve.fastSpatial.transform(t)
          : SpringCurve.fastSpatial.transform(start) *
                SpringCurve.fastEffects.flipped.transform(
                  (t / start).clamp(0.0, 1.0),
                );
      return 0.92 + 0.08 * amount;
    },
  );

  @override
  bool didPop(T? result) {
    final start = animation!.value;
    final popped = super.didPop(result);
    if (popped && start > 0) _exitStart = start;
    return popped;
  }

  @override
  Widget buildTransitions(
    BuildContext context,
    Animation<double> animation,
    Animation<double> secondaryAnimation,
    Widget child,
  ) => super.buildTransitions(
    context,
    animation,
    secondaryAnimation,
    reduced ? child : ScaleTransition(scale: _scale, child: child),
  );
}

/// A single effects clock keeps the container and its content in sync.
/// Theme changes are already interpolated by MaterialApp.
class AnimatedTones extends StatefulWidget {
  const AnimatedTones({
    super.key,
    required this.background,
    required this.foreground,
    this.spring,
    required this.builder,
  });

  final Color background;
  final Color foreground;
  final SpringCurve? spring;
  final Widget Function(BuildContext, Color, Color) builder;

  @override
  State<AnimatedTones> createState() => _AnimatedTonesState();
}

class _AnimatedTonesState extends State<AnimatedTones>
    with SingleTickerProviderStateMixin {
  SpringCurve get _spring => widget.spring ?? SpringCurve.fastEffects;

  late final _controller = AnimationController(
    vsync: this,
    duration: _spring.duration,
    value: 1,
  );
  late Color _background = widget.background;
  late Color _foreground = widget.foreground;
  late ColorScheme _scheme;

  double get _amount => _spring.transform(_controller.value).clamp(0.0, 1.0);

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _scheme = Theme.of(context).colorScheme;
    if (reduceMotion(context)) _controller.value = 1;
  }

  @override
  void didUpdateWidget(AnimatedTones oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.spring != oldWidget.spring) {
      _controller.duration = _spring.duration;
    }
    if (widget.background == oldWidget.background &&
        widget.foreground == oldWidget.foreground) {
      return;
    }
    if (reduceMotion(context) || _scheme != Theme.of(context).colorScheme) {
      _controller.value = 1;
      return;
    }
    final t = _amount;
    _background = Color.lerp(_background, oldWidget.background, t)!;
    _foreground = Color.lerp(_foreground, oldWidget.foreground, t)!;
    _controller.forward(from: 0);
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: _controller,
    builder: (context, _) {
      if (_controller.isCompleted) {
        return widget.builder(context, widget.background, widget.foreground);
      }
      final t = _amount;
      return widget.builder(
        context,
        Color.lerp(_background, widget.background, t)!,
        Color.lerp(_foreground, widget.foreground, t)!,
      );
    },
  );
}

/// Plays a spatial-spring scale "pop" whenever [trigger] changes, such as a
/// selection or a state change. Skipped when motion is reduced.
class SpringBounce extends StatefulWidget {
  const SpringBounce({
    super.key,
    required this.trigger,
    required this.child,
    this.from = 0.82,
    this.animateOnMount = true,
    this.delay = Duration.zero,
  });

  final Object? trigger;
  final Widget child;
  final double from;
  final bool animateOnMount;
  final Duration delay;

  @override
  State<SpringBounce> createState() => _SpringBounceState();
}

class _SpringBounceState extends State<SpringBounce>
    with SingleTickerProviderStateMixin {
  static final Duration _bounceDuration =
      SpringCurve.fastSpatial.duration * 1.6;
  late Duration _activeDelay = widget.animateOnMount
      ? widget.delay
      : Duration.zero;
  late final _controller = AnimationController(
    vsync: this,
    duration: _activeDelay + _bounceDuration,
    value: widget.animateOnMount ? 0 : 1,
  );

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (reduceMotion(context)) {
      _activeDelay = Duration.zero;
      _controller.value = 1;
    } else if (_controller.isDismissed) {
      _bounce();
    }
  }

  @override
  void didUpdateWidget(SpringBounce oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.trigger != oldWidget.trigger || widget.from != oldWidget.from) {
      _bounce();
    }
  }

  void _bounce() {
    if (widget.from == 1 || reduceMotion(context)) {
      _activeDelay = Duration.zero;
      _controller.value = 1;
      return;
    }
    _activeDelay = widget.delay;
    _controller.duration = _activeDelay + _bounceDuration;
    _controller.forward(from: 0);
  }

  double _scale() {
    final value = _controller.value;
    if (value >= 1 || widget.from == 1) {
      return 1;
    }
    final delayMicros = _activeDelay.inMicroseconds;
    final totalMicros =
        (_controller.duration ?? _bounceDuration).inMicroseconds;
    if (delayMicros <= 0 || totalMicros <= delayMicros) {
      final t = SpringCurve.fastSpatial.transform(value);
      return widget.from + (1 - widget.from) * t;
    }
    final delayRatio = delayMicros / totalMicros;
    if (value < delayRatio) {
      return 1;
    }
    final u = ((value - delayRatio) / (1 - delayRatio)).clamp(0.0, 1.0);
    final t = SpringCurve.fastSpatial.transform(u);
    return widget.from + (1 - widget.from) * t;
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: _controller,
      builder: (context, child) =>
          Transform.scale(scale: _scale(), child: child),
      child: widget.child,
    );
  }
}

/// Animates a double toward [value] with a spring; the builder receives the
/// current (possibly overshooting) value. Interruptions continue smoothly
/// from the current value.
class SpringValue extends StatefulWidget {
  const SpringValue({
    super.key,
    required this.value,
    required this.builder,
    this.initialValue,
    this.spring,
    this.child,
  });

  final double value;

  /// Optional starting position for an entrance animation on first mount.
  final double? initialValue;
  final SpringCurve? spring;
  final ValueWidgetBuilder<double> builder;
  final Widget? child;

  @override
  State<SpringValue> createState() => _SpringValueState();
}

class _SpringValueState extends State<SpringValue>
    with SingleTickerProviderStateMixin {
  late final _controller = AnimationController.unbounded(
    vsync: this,
    value: widget.initialValue ?? widget.value,
  );

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (reduceMotion(context)) {
      _controller.value = widget.value;
    } else if (!_controller.isAnimating && _controller.value != widget.value) {
      _animateToTarget();
    }
  }

  @override
  void didUpdateWidget(SpringValue oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.value == oldWidget.value && widget.spring == oldWidget.spring) {
      return;
    }
    if (reduceMotion(context)) {
      _controller.value = widget.value;
      return;
    }
    _animateToTarget();
  }

  void _animateToTarget() {
    _controller.animateWith(
      SpringSimulation(
        (widget.spring ?? SpringCurve.defaultSpatial).description,
        _controller.value,
        widget.value,
        _controller.velocity,
        snapToEnd: true,
      ),
    );
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: _controller,
      builder: (context, child) =>
          widget.builder(context, _controller.value, child),
      child: widget.child,
    );
  }
}

/// Material 3 Expressive page entrance: children cascade in from below with a
/// spatial spring (slight overshoot) and fade in with an effects spring.
///
/// Plays once when first mounted. Children inserted later (for example a
/// group revealed by a switch) appear with their own transitions instead of
/// replaying the cascade.
class StaggeredEntrance extends StatefulWidget {
  const StaggeredEntrance({
    super.key,
    required this.children,
    this.step = const Duration(milliseconds: 45),
    this.distance = 36,
    this.maxStaggered = 7,
    this.layoutBuilder,
  });

  final List<Widget> children;
  final Duration step;
  final double distance;
  final int maxStaggered;
  final Widget Function(List<Widget> children)? layoutBuilder;

  @override
  State<StaggeredEntrance> createState() => _StaggeredEntranceState();
}

class _StaggeredEntranceState extends State<StaggeredEntrance>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller;
  late final int _count = math.min(widget.children.length, widget.maxStaggered);

  Duration get _spring => SpringCurve.slowSpatial.duration;

  @override
  void initState() {
    super.initState();
    final total = widget.step * math.max(0, _count - 1) + _spring;
    _controller = AnimationController(vsync: this, duration: total);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (reduceMotion(context)) {
      _controller.value = 1;
    } else if (_controller.isDismissed) {
      final entrance = context.getInheritedWidgetOfExactType<_PageEntrance>();
      _controller.forward(from: entrance?.progress(_controller.duration!));
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  // Every child keeps the same wrapper for the widget's whole life so the
  // element tree never changes shape (and children never lose state) when the
  // entrance completes. At rest the wrapper is an identity transform.
  Widget _item(int index, Widget child) {
    if (_count <= 0) {
      return child;
    }
    index = math.min(index, _count - 1);
    final totalMicros = _controller.duration?.inMicroseconds ?? 0;
    if (totalMicros <= 0) {
      return child;
    }
    final double start = ((widget.step.inMicroseconds * index) / totalMicros)
        .clamp(0.0, 0.99)
        .toDouble();
    final double end = (start + _spring.inMicroseconds / totalMicros)
        .clamp(math.min(1.0, start + 0.001), 1.0)
        .toDouble();
    final double fadeEnd = math
        .max(start + 0.001, math.min(1.0, start + 0.45 * (end - start)))
        .clamp(0.0, 1.0)
        .toDouble();
    final move = Interval(start, end, curve: SpringCurve.slowSpatial);
    final fade = Interval(start, fadeEnd, curve: SpringCurve.defaultEffects);
    return AnimatedBuilder(
      animation: _controller,
      builder: (context, child) {
        final t = _controller.value;
        return Opacity(
          opacity: fade.transform(t).clamp(0.0, 1.0),
          child: Transform.translate(
            offset: Offset(0, widget.distance * (1 - move.transform(t))),
            child: child,
          ),
        );
      },
      child: child,
    );
  }

  @override
  Widget build(BuildContext context) {
    final items = <Widget>[
      for (var i = 0; i < widget.children.length; i++)
        _item(i, widget.children[i]),
    ];
    return widget.layoutBuilder?.call(items) ??
        Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: items);
  }
}

/// Material 3 Expressive "fade through" switcher for top-level pages, such as
/// the destinations of a navigation bar or rail.
///
/// The outgoing page fades out on a fast effects spring and the incoming page
/// fades in on a default effects spring, so the previous page leaves as a
/// continuous fade instead of popping out.
///
/// The incoming page starts while the outgoing one is almost gone. Waiting for
/// the outgoing page to turn fully transparent leaves the screen empty for a
/// few frames, which reads as a flicker; the short overlap keeps something on
/// screen the whole way through.
///
/// Each spring drives its own half of the transition. Remapping a spring that
/// already spans the whole timeline with an [Interval] compresses the exit
/// into the last few frames, which reads as the previous page popping out.
///
/// The page and its staggered groups share the switch timestamp. A frame
/// that misses the overlap can still paint the new content immediately.
class FadeThroughSwitcher extends StatefulWidget {
  const FadeThroughSwitcher({
    super.key,
    required this.child,
    this.exitSpring,
    this.enterSpring,
    this.enterStretch = 1.6,
  });

  final Widget child;

  /// Spring that fades the outgoing page out. Defaults to the fast effects
  /// spring, as the fade-through transition leaves quickly.
  final SpringCurve? exitSpring;

  /// Spring that fades the incoming page in. Defaults to the default effects
  /// spring.
  final SpringCurve? enterSpring;

  /// How much longer than its natural length the entrance spring runs, so the
  /// page settles softly while its groups cascade in.
  final double enterStretch;

  @override
  State<FadeThroughSwitcher> createState() => _FadeThroughSwitcherState();
}

class _FadeThroughSwitcherState extends State<FadeThroughSwitcher>
    with TickerProviderStateMixin {
  /// Opacity below which a fading page counts as gone and the next page may
  /// start to appear.
  ///
  /// The two pages overlap only while the outgoing one is below this value, so
  /// the hand-off never shows an empty screen.
  static const double _goneOpacity = 0.6;

  _PageEntry? _current;
  final List<_PageEntry> _outgoing = <_PageEntry>[];

  /// Pages that left the tree and wait for their controllers to be disposed.
  final List<_PageEntry> _spent = <_PageEntry>[];
  Widget? _pending;
  Duration? _switchTime;
  int _entryNumber = 0;
  bool _reducedMotion = false;
  bool _updateScheduled = false;

  @override
  void initState() {
    super.initState();
    // The first page is shown as is; its groups play their own entrance.
    _current = _newEntry(widget.child, animate: false);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _reducedMotion = reduceMotion(context);
    if (_reducedMotion) {
      for (final entry in _outgoing) {
        entry.exit.value = 1;
      }
      _settle();
      _current?.enter.value = 1;
    }
  }

  @override
  void didUpdateWidget(covariant FadeThroughSwitcher oldWidget) {
    super.didUpdateWidget(oldWidget);
    final current = _current;
    if (current != null &&
        Widget.canUpdate(widget.child, current.entrance.child)) {
      current.entrance = _PageEntrance(
        start: current.entrance.start,
        child: widget.child,
      );
      return;
    }
    final pending = _pending;
    if (pending != null && Widget.canUpdate(widget.child, pending)) {
      _pending = widget.child;
      return;
    }
    if (current != null) {
      // Freeze a half-finished entrance so the page fades out from where it
      // currently is instead of jumping.
      current.enter.stop();
      _current = null;
      _outgoing.add(current);
      _startExit(current);
    }
    _switchTime ??= SchedulerBinding.instance.currentFrameTimeStamp;
    _pending = widget.child;
    // A zero-length exit (reduced motion) completes synchronously, so settle
    // right away instead of leaving a blank frame behind.
    _settle();
    _scheduleUpdate();
  }

  @override
  void dispose() {
    _current?.dispose();
    for (final entry in <_PageEntry>[..._outgoing, ..._spent]) {
      entry.dispose();
    }
    super.dispose();
  }

  SpringCurve get _exitSpring => widget.exitSpring ?? SpringCurve.fastEffects;

  SpringCurve get _enterSpring =>
      widget.enterSpring ?? SpringCurve.defaultEffects;

  Duration _exitDuration(SpringCurve spring) =>
      _reducedMotion ? Duration.zero : spring.duration;

  Duration _enterDuration(SpringCurve spring) =>
      _reducedMotion ? Duration.zero : spring.duration * widget.enterStretch;

  _PageEntry _newEntry(Widget child, {required bool animate}) {
    final exitSpring = _exitSpring;
    final enterSpring = _enterSpring;
    final enter = AnimationController(
      vsync: this,
      duration: _enterDuration(enterSpring),
    );
    final exit = AnimationController(
      vsync: this,
      duration: _exitDuration(exitSpring),
    );
    final entrance = _PageEntrance(start: _switchTime, child: child);
    final entry = _PageEntry(
      key: ValueKey<int>(_entryNumber++),
      entrance: entrance,
      enter: enter,
      exit: exit,
      enterCurve: enterSpring,
      exitSpring: exitSpring,
    );
    exit.addListener(_onExitProgress);
    if (animate) {
      enter.forward(from: entrance.progress(enter.duration!));
    } else {
      enter.value = 1;
    }
    return entry;
  }

  void _startExit(_PageEntry entry) {
    entry.exit.duration = _exitDuration(entry.exitSpring);
    entry.exit.forward();
  }

  double _opacityOf(_PageEntry entry) {
    final exiting = entry.exitSpring.transform(entry.exit.value);
    return (entry.enterCurve.transform(entry.enter.value) * (1 - exiting))
        .clamp(0.0, 1.0);
  }

  bool _isGone(_PageEntry entry) =>
      entry.exit.isCompleted || _opacityOf(entry) <= _goneOpacity;

  /// Fading pages report their progress here. A page that finishes while the
  /// tree is being built (a zero-length animation completes synchronously)
  /// waits for the end of the frame; anything else settles in the same frame.
  void _onExitProgress() {
    if (!_hasWork) {
      return;
    }
    if (SchedulerBinding.instance.schedulerPhase ==
        SchedulerPhase.persistentCallbacks) {
      _scheduleUpdate();
      return;
    }
    setState(_settle);
  }

  /// Whether a page finished fading out or the pending page can be mounted.
  bool get _hasWork {
    if (_outgoing.any((entry) => entry.exit.isCompleted)) {
      return true;
    }
    return _pending != null && _outgoing.every(_isGone);
  }

  /// Animation callbacks can fire while the tree is being built, so the state
  /// changes they cause wait for the end of the frame.
  void _scheduleUpdate() {
    if (_updateScheduled) {
      return;
    }
    _updateScheduled = true;
    SchedulerBinding.instance.addPostFrameCallback((_) {
      _updateScheduled = false;
      if (mounted) {
        setState(_settle);
      }
    });
  }

  /// Drops the pages that finished fading out and mounts the pending page once
  /// every fading page is visually gone.
  void _settle() {
    final finished = _outgoing
        .where((entry) => entry.exit.isCompleted)
        .toList(growable: false);
    if (finished.isNotEmpty) {
      _outgoing.removeWhere((entry) => entry.exit.isCompleted);
      _spent.addAll(finished);
      // Dispose once the rebuild has taken these pages out of the tree.
      SchedulerBinding.instance.addPostFrameCallback((_) {
        for (final entry in _spent) {
          entry.dispose();
        }
        _spent.clear();
      });
    }
    final pending = _pending;
    if (pending != null && _outgoing.every(_isGone)) {
      _pending = null;
      _current = _newEntry(pending, animate: true);
      _switchTime = null;
    }
  }

  @override
  Widget build(BuildContext context) {
    final current = _current;
    return Stack(
      alignment: Alignment.center,
      children: <Widget>[
        for (final entry in _outgoing) _buildEntry(entry, ignoring: true),
        if (current != null) _buildEntry(current),
      ],
    );
  }

  Widget _buildEntry(_PageEntry entry, {bool ignoring = false}) {
    final page = AnimatedBuilder(
      animation: entry.animation,
      builder: (context, child) =>
          Opacity(opacity: _opacityOf(entry), child: child),
      child: entry.entrance,
    );
    // The wrapper keeps the same shape for a page's whole life: swapping in a
    // different widget when it starts to leave would rebuild the page's
    // subtree and replay its entrance, so the outgoing content would jump.
    return KeyedSubtree(
      key: entry.key,
      child: ExcludeSemantics(
        excluding: ignoring,
        child: IgnorePointer(ignoring: ignoring, child: page),
      ),
    );
  }
}

/// Clamped effects opacity paired with spatial scale-in / effects scale-out
/// for compact indicator icons inside list tiles and cards.
class FadeScaleSwitch extends StatelessWidget {
  const FadeScaleSwitch({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    if (reduceMotion(context)) return child;
    return AnimatedSwitcher(
      duration: SpringCurve.fastSpatial.duration,
      reverseDuration: SpringCurve.fastEffects.duration,
      layoutBuilder: (current, previous) => Stack(
        alignment: Alignment.center,
        children: [
          for (final item in [...previous, ?current])
            ExcludeSemantics(
              key: item.key,
              excluding: item != current,
              child: IgnorePointer(ignoring: item != current, child: item),
            ),
        ],
      ),
      transitionBuilder: _transition,
      child: child,
    );
  }

  static Widget _transition(Widget child, Animation<double> animation) =>
      _FadeScaleTransition(animation: animation, child: child);
}

// AnimatedSwitcher builds a transition before it knows when it will exit.
// CurvedAnimation follows changes in direction, including interrupted entries.
class _FadeScaleTransition extends StatefulWidget {
  const _FadeScaleTransition({required this.animation, required this.child});

  final Animation<double> animation;
  final Widget child;

  @override
  State<_FadeScaleTransition> createState() => _FadeScaleTransitionState();
}

class _FadeScaleTransitionState extends State<_FadeScaleTransition> {
  late final _fade = CurvedAnimation(
    parent: widget.animation,
    curve: SpringCurve.fastEffects,
    reverseCurve: SpringCurve.fastEffects.flipped,
  );
  late final _size = CurvedAnimation(
    parent: widget.animation,
    curve: SpringCurve.fastSpatial,
    reverseCurve: SpringCurve.fastEffects.flipped,
  );

  @override
  void dispose() {
    _fade.dispose();
    _size.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => FadeTransition(
    opacity: _fade,
    child: ScaleTransition(
      scale: Tween<double>(begin: 0.72, end: 1).animate(_size),
      child: widget.child,
    ),
  );
}

/// Sequential Material 3 Expressive fade-through swap for changing content
/// inside an already-mounted card or header.
///
/// The outgoing child fades out cleanly with `fastEffects` first; only after
/// it exits does the incoming child enter with `defaultEffects` opacity and a
/// subtle `fastSpatial` offset/scale motion, avoiding cross-fade text ghosting.
class FadeThroughSwap extends StatefulWidget {
  const FadeThroughSwap({
    super.key,
    required this.child,
    this.animateSize = false,
    this.alignment = Alignment.topLeft,
    this.enterOffset = const Offset(0, 6),
    this.enterScale = 1.0,
    this.exitScale = 1.0,
    this.clipBehavior = Clip.hardEdge,
    this.useFadeTransition = false,
  });

  final Widget child;
  final bool animateSize;
  final AlignmentGeometry alignment;
  final Offset enterOffset;
  final double enterScale;
  final double exitScale;
  final Clip clipBehavior;

  /// Keep the enclosing FAB's single visibility Opacity separate from its label.
  final bool useFadeTransition;

  @override
  State<FadeThroughSwap> createState() => _FadeThroughSwapState();
}

class _FadeThroughSwapState extends State<FadeThroughSwap>
    with SingleTickerProviderStateMixin {
  // The two parts are sequential. Use the visible part of each spring so
  // the invisible settling tail of the exit cannot delay the entrance.
  static final _exitDuration = SpringCurve.fastEffects.duration * 0.4;
  static final _enterDuration = SpringCurve.defaultEffects.duration * 0.7;
  static final double _split =
      _exitDuration.inMicroseconds /
      (_exitDuration + _enterDuration).inMicroseconds;

  late final _controller = AnimationController(
    vsync: this,
    duration: _exitDuration + _enterDuration,
    value: 1,
  )..addStatusListener(_handleStatus);

  Widget? _outgoing;
  int _generation = 0;
  var _exitFrom = (opacity: 1.0, offset: Offset.zero, scale: 1.0);

  void _handleStatus(AnimationStatus status) {
    if (status == AnimationStatus.completed) {
      _outgoing = null;
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (reduceMotion(context) && !_controller.isCompleted) {
      _controller.value = 1;
    }
  }

  @override
  void didUpdateWidget(FadeThroughSwap oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (Widget.canUpdate(oldWidget.child, widget.child)) return;
    if (reduceMotion(context)) {
      _controller.value = 1;
      return;
    }
    // During exit the target is still invisible. Just replace that target.
    if (_controller.value < _split) return;
    _exitFrom = _enterPose(oldWidget);
    _outgoing = oldWidget.child;
    _generation++;
    _controller.forward(from: 0);
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  ({double opacity, Offset offset, double scale}) _enterPose(
    FadeThroughSwap swap,
  ) {
    final t = ((_controller.value - _split) / (1 - _split)).clamp(0.0, 1.0);
    final spatial = SpringCurve.fastSpatial.transform(t);
    return (
      opacity: SpringCurve.defaultEffects.transform(t).clamp(0.0, 1.0),
      offset: swap.enterOffset * (1 - spatial),
      scale: swap.enterScale + (1 - swap.enterScale) * spatial,
    );
  }

  Widget _layer(Widget child, {required bool exiting}) {
    final pose = exiting ? _exitFrom : _enterPose(widget);
    final exit = exiting
        ? SpringCurve.fastEffects
              .transform(_controller.value / _split)
              .clamp(0.0, 1.0)
        : 0.0;
    final opacity = pose.opacity * (1 - exit);
    final scale = pose.scale + (widget.exitScale - pose.scale) * exit;
    // Keep the exact same keyed path while measuring, entering, resting and
    // leaving. Only the incoming layer determines the AnimatedSize target.
    final overlay = exiting && widget.animateSize;
    final edge = overlay ? 0.0 : null;
    final transformed = Transform.translate(
      offset: pose.offset,
      child: Transform.scale(scale: math.max(0.0, scale), child: child),
    );
    return Positioned(
      key: ValueKey(exiting ? _generation - 1 : _generation),
      left: edge,
      top: edge,
      right: edge,
      bottom: edge,
      child: OverflowBox(
        fit: OverflowBoxFit.deferToChild,
        alignment: widget.alignment,
        minWidth: edge,
        minHeight: edge,
        maxHeight: overlay ? double.infinity : null,
        child: ExcludeSemantics(
          excluding: exiting,
          child: IgnorePointer(
            ignoring: exiting || opacity == 0,
            child: widget.useFadeTransition
                ? FadeTransition(
                    opacity: AlwaysStoppedAnimation(opacity),
                    child: transformed,
                  )
                : Opacity(opacity: opacity, child: transformed),
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final content = AnimatedBuilder(
      animation: _controller,
      builder: (context, _) {
        final outgoing = _outgoing;
        final exiting = outgoing != null && _controller.value < _split;
        return Stack(
          fit: StackFit.passthrough,
          alignment: widget.alignment,
          clipBehavior: widget.clipBehavior,
          children: [
            if (!exiting || widget.animateSize)
              _layer(widget.child, exiting: false),
            if (exiting) _layer(outgoing, exiting: true),
          ],
        );
      },
    );
    if (!widget.animateSize || reduceMotion(context)) return content;
    return AnimatedSize(
      duration: SpringCurve.defaultSpatial.duration,
      curve: SpringCurve.defaultSpatial,
      alignment: widget.alignment,
      clipBehavior: widget.clipBehavior,
      child: content,
    );
  }
}

class _PageEntry {
  _PageEntry({
    required this.key,
    required this.entrance,
    required this.enter,
    required this.exit,
    required this.enterCurve,
    required this.exitSpring,
  }) : animation = Listenable.merge(<Listenable>[enter, exit]);

  final ValueKey<int> key;
  _PageEntrance entrance;
  final AnimationController enter;
  final AnimationController exit;
  final Curve enterCurve;
  final SpringCurve exitSpring;
  final Listenable animation;
  bool _disposed = false;

  void dispose() {
    if (_disposed) {
      return;
    }
    _disposed = true;
    enter.dispose();
    exit.dispose();
  }
}

/// Carry the time spent waiting for the outgoing page through the first
/// layout. The page and its sections must not both start fully transparent
/// if the previous frame already exhausted the exit animation.
class _PageEntrance extends InheritedWidget {
  const _PageEntrance({required this.start, required super.child});

  final Duration? start;

  double progress(Duration duration) {
    final began = start;
    if (began == null) return 0;
    if (duration == Duration.zero) return 1;
    final elapsed = SchedulerBinding.instance.currentFrameTimeStamp - began;
    return (elapsed.inMicroseconds / duration.inMicroseconds).clamp(0.0, 1.0);
  }

  @override
  bool updateShouldNotify(_PageEntrance oldWidget) => false;
}

/// Smoothly reveals or collapses [child] vertically and fades it in/out using
/// Material 3 Expressive springs.
///
/// While [visible] is false and the collapse animation finishes, [child] is
/// unmounted so hidden interactive controls cannot receive focus or hits.
class AnimatedReveal extends StatefulWidget {
  const AnimatedReveal({
    super.key,
    required this.visible,
    required this.child,
    this.alignment = Alignment.topCenter,
    this.layoutBuilder,
  });

  final bool visible;
  final Widget child;
  final AlignmentGeometry alignment;

  /// Lets adjacent content share the exact height progress, including when
  /// the reveal is interrupted or system animations are disabled.
  final Widget Function(BuildContext, double, Widget)? layoutBuilder;

  @override
  State<AnimatedReveal> createState() => _AnimatedRevealState();
}

class _AnimatedRevealState extends State<AnimatedReveal>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller;
  late final CurvedAnimation _sizeAnimation;
  late final CurvedAnimation _fadeAnimation;
  Widget? _cachedChild;

  @override
  void initState() {
    super.initState();
    _controller = AnimationController(
      vsync: this,
      value: widget.visible ? 1.0 : 0.0,
    );
    _sizeAnimation = CurvedAnimation(
      parent: _controller,
      curve: SpringCurve.defaultSpatial,
      reverseCurve: SpringCurve.defaultEffects.flipped,
    );
    _fadeAnimation = CurvedAnimation(
      parent: _controller,
      curve: Interval(0.0, 0.7, curve: SpringCurve.defaultEffects),
      reverseCurve: Interval(0.0, 0.8, curve: SpringCurve.fastEffects).flipped,
    );
    _controller.addStatusListener(_handleStatus);
    if (widget.visible) {
      _cachedChild = widget.child;
    }
  }

  void _handleStatus(AnimationStatus status) {
    if (status == AnimationStatus.dismissed && !widget.visible && mounted) {
      _cachedChild = null;
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (reduceMotion(context)) _controller.value = widget.visible ? 1 : 0;
  }

  @override
  void didUpdateWidget(covariant AnimatedReveal oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.visible) {
      _cachedChild = widget.child;
    }
    if (widget.visible != oldWidget.visible) {
      if (reduceMotion(context)) {
        _controller.value = widget.visible ? 1 : 0;
      } else if (widget.visible) {
        _controller.duration = SpringCurve.defaultSpatial.duration;
        _controller.forward();
      } else {
        _controller.duration = SpringCurve.defaultEffects.duration;
        _controller.reverse();
      }
    }
  }

  @override
  void dispose() {
    _controller.removeStatusListener(_handleStatus);
    _fadeAnimation.dispose();
    _sizeAnimation.dispose();
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: _controller,
      builder: (context, _) {
        final sizeFactor = math.max(0.0, _sizeAnimation.value);
        final fadeFactor = _fadeAnimation.value.clamp(0.0, 1.0);
        final reveal =
            _cachedChild == null || (!widget.visible && _controller.isDismissed)
            ? const SizedBox.shrink()
            : ClipRect(
                child: Align(
                  alignment: widget.alignment,
                  heightFactor: sizeFactor,
                  child: ExcludeFocus(
                    excluding: !widget.visible,
                    child: IgnorePointer(
                      ignoring: !widget.visible,
                      child: Opacity(opacity: fadeFactor, child: _cachedChild),
                    ),
                  ),
                ),
              );
        return widget.layoutBuilder?.call(context, sizeFactor, reveal) ??
            reveal;
      },
    );
  }
}

/// Plays a non-blocking tonal wash pulse on [child] whenever [pulse] increments.
///
/// Supports an optional [delay] inside the same [AnimationController] so a
/// cross-page navigation can wait for the page transition to settle without
/// allocating standalone timers.
class HighlightPulse extends StatefulWidget {
  const HighlightPulse({
    super.key,
    required this.pulse,
    required this.color,
    required this.child,
    this.delay = Duration.zero,
  });

  final int pulse;
  final Color color;
  final Widget child;
  final Duration delay;

  @override
  State<HighlightPulse> createState() => _HighlightPulseState();
}

class _HighlightPulseState extends State<HighlightPulse>
    with SingleTickerProviderStateMixin {
  static const Duration _activeDuration = Duration(milliseconds: 950);

  late final AnimationController _controller = AnimationController(vsync: this);
  int _lastStartedPulse = 0;

  bool _reducedMotion = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final reduced = reduceMotion(context);
    final changed = reduced != _reducedMotion;
    _reducedMotion = reduced;
    if (widget.pulse > 0 && widget.pulse != _lastStartedPulse) {
      _lastStartedPulse = widget.pulse;
      _startPulse();
    } else if (changed && _controller.isAnimating) {
      _startPulse();
    }
  }

  @override
  void didUpdateWidget(covariant HighlightPulse oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.pulse != oldWidget.pulse && widget.pulse > 0) {
      _lastStartedPulse = widget.pulse;
      _startPulse();
    }
  }

  void _startPulse() {
    if (_reducedMotion) {
      // Page switches complete immediately with reduced motion, so hold a
      // static tint with no animated ramp or fade.
      _controller.duration = _activeDuration;
      _controller.forward(from: 0);
      return;
    }
    _controller.duration = widget.delay + _activeDuration;
    _controller.forward(from: 0);
  }

  double _intensity() {
    if (widget.pulse <= 0 || !_controller.isAnimating) {
      return 0;
    }
    if (_reducedMotion) {
      return 1.0;
    }
    final totalMicros =
        (_controller.duration ?? _activeDuration).inMicroseconds;
    if (totalMicros <= 0) {
      return 0;
    }
    final delayRatio = (widget.delay.inMicroseconds / totalMicros).clamp(
      0.0,
      0.9,
    );
    final activeSpan = 1.0 - delayRatio;
    final t = _controller.value;
    if (t <= delayRatio || activeSpan <= 0) {
      return 0;
    }
    final u = ((t - delayRatio) / activeSpan).clamp(0.0, 1.0);
    if (u < 0.22) {
      return SpringCurve.fastEffects.transform(u / 0.22).clamp(0.0, 1.0);
    }
    if (u < 0.42) {
      return 1.0;
    }
    return (1.0 - Curves.easeOutCubic.transform((u - 0.42) / 0.58)).clamp(
      0.0,
      1.0,
    );
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: _controller,
      builder: (context, child) {
        final alpha = (46 * _intensity()).round();
        return DecoratedBox(
          decoration: BoxDecoration(
            color: alpha > 0
                ? widget.color.withAlpha(alpha)
                : Colors.transparent,
          ),
          child: child,
        );
      },
      child: widget.child,
    );
  }
}
