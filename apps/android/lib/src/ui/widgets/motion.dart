import 'dart:math' as math;

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../theme/app_theme.dart';

/// Whether the platform asked to remove animations (accessibility setting).
bool reduceMotion(BuildContext context) =>
    MediaQuery.maybeDisableAnimationsOf(context) ?? false;

/// The spring's natural length, or zero when motion is reduced.
Duration springDuration(BuildContext context, SpringCurve spring) =>
    reduceMotion(context) ? Duration.zero : spring.duration;

/// Plays a spatial-spring scale "pop" whenever [trigger] changes, such as a
/// selection or a state change. Skipped when motion is reduced.
class SpringBounce extends StatelessWidget {
  const SpringBounce({
    super.key,
    required this.trigger,
    required this.child,
    this.from = 0.82,
  });

  final Object? trigger;
  final Widget child;
  final double from;

  @override
  Widget build(BuildContext context) {
    if (reduceMotion(context) || from == 1.0) {
      return child;
    }
    return TweenAnimationBuilder<double>(
      key: ValueKey<Object?>(trigger),
      tween: Tween<double>(begin: from, end: 1),
      duration: SpringCurve.fastSpatial.duration * 1.6,
      curve: SpringCurve.fastSpatial,
      builder: (context, scale, child) =>
          Transform.scale(scale: scale, child: child),
      child: child,
    );
  }
}

/// Animates a double toward [value] with a spring; the builder receives the
/// current (possibly overshooting) value. Interruptions continue smoothly
/// from the current value.
class SpringValue extends StatelessWidget {
  const SpringValue({
    super.key,
    required this.value,
    required this.builder,
    this.spring,
    this.child,
  });

  final double value;
  final SpringCurve? spring;
  final ValueWidgetBuilder<double> builder;
  final Widget? child;

  @override
  Widget build(BuildContext context) {
    final curve = spring ?? SpringCurve.defaultSpatial;
    return TweenAnimationBuilder<double>(
      tween: Tween<double>(end: value),
      duration: springDuration(context, curve),
      curve: curve,
      builder: builder,
      child: child,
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
  });

  final List<Widget> children;
  final Duration step;
  final double distance;
  final int maxStaggered;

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
    if (_controller.isAnimating || _controller.isCompleted) {
      return;
    }
    if (reduceMotion(context)) {
      _controller.value = 1;
    } else {
      _controller.forward();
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
    final move = CurvedAnimation(
      parent: _controller,
      curve: Interval(start, end, curve: SpringCurve.slowSpatial),
    );
    final fade = CurvedAnimation(
      parent: _controller,
      curve: Interval(start, fadeEnd, curve: SpringCurve.defaultEffects),
    );
    return AnimatedBuilder(
      animation: _controller,
      builder: (context, child) => Opacity(
        opacity: fade.value.clamp(0.0, 1.0),
        child: Transform.translate(
          offset: Offset(0, widget.distance * (1 - move.value)),
          child: child,
        ),
      ),
      child: child,
    );
  }

  @override
  Widget build(BuildContext context) {
    final children = widget.children;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        for (var index = 0; index < children.length; index++)
          _item(index, children[index]),
      ],
    );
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
/// The incoming page is mounted only when it starts to appear, so its own
/// entrance ([StaggeredEntrance]) is played in full. With reduced motion both
/// halves are skipped and pages swap instantly.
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
  }

  @override
  void didUpdateWidget(covariant FadeThroughSwitcher oldWidget) {
    super.didUpdateWidget(oldWidget);
    final current = _current;
    if (current != null && Widget.canUpdate(widget.child, current.child)) {
      current.child = widget.child;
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

  Duration _enterDuration(SpringCurve spring) => _reducedMotion
      ? Duration.zero
      : spring.duration * widget.enterStretch;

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
    final entry = _PageEntry(
      key: ValueKey<int>(_entryNumber++),
      child: child,
      enter: enter,
      exit: exit,
      enterCurve: _StretchedCurve(enterSpring, widget.enterStretch),
      exitSpring: exitSpring,
    );
    exit.addListener(_onExitProgress);
    if (animate) {
      enter.forward();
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
    final exiting = entry.exitCurve.transform(entry.exit.value);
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
      child: entry.child,
    );
    // The wrapper keeps the same shape for a page's whole life: swapping in a
    // different widget when it starts to leave would rebuild the page's
    // subtree and replay its entrance, so the outgoing content would jump.
    return KeyedSubtree(
      key: entry.key,
      child: IgnorePointer(ignoring: ignoring, child: page),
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
    return AnimatedSwitcher(
      duration: springDuration(context, SpringCurve.fastSpatial),
      switchInCurve: Curves.linear,
      reverseDuration: springDuration(context, SpringCurve.fastEffects),
      switchOutCurve: Curves.linear,
      transitionBuilder: (child, animation) {
        final scaleCurve = animation.status == AnimationStatus.reverse
            ? SpringCurve.fastEffects
            : SpringCurve.fastSpatial;
        return FadeTransition(
          opacity: animation.drive(CurveTween(curve: SpringCurve.fastEffects)),
          child: ScaleTransition(
            scale: animation.drive(
              Tween<double>(
                begin: 0.72,
                end: 1.0,
              ).chain(CurveTween(curve: scaleCurve)),
            ),
            child: child,
          ),
        );
      },
      child: child,
    );
  }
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
  });

  final Widget child;
  final bool animateSize;
  final AlignmentGeometry alignment;
  final Offset enterOffset;
  final double enterScale;
  final double exitScale;
  final Clip clipBehavior;

  @override
  State<FadeThroughSwap> createState() => _FadeThroughSwapState();
}

class _FadeThroughSwapState extends State<FadeThroughSwap>
    with SingleTickerProviderStateMixin {
  static const Duration _exitDuration = Duration(milliseconds: 90);
  static const Duration _enterDuration = Duration(milliseconds: 220);
  static const Duration _totalDuration = Duration(milliseconds: 310);

  static final double _split =
      _exitDuration.inMicroseconds / _totalDuration.inMicroseconds;

  late final AnimationController _controller = AnimationController(
    vsync: this,
    duration: _exitDuration + _enterDuration,
    value: 1.0,
  );
  late Widget _outgoingChild;
  late Widget _incomingChild;
  bool _swapping = false;

  @override
  void initState() {
    super.initState();
    _outgoingChild = widget.child;
    _incomingChild = widget.child;
    _controller.addStatusListener(_handleStatus);
  }

  void _handleStatus(AnimationStatus status) {
    if (status == AnimationStatus.completed && mounted) {
      setState(() {
        _swapping = false;
        _outgoingChild = _incomingChild;
      });
    }
  }

  @override
  void didUpdateWidget(covariant FadeThroughSwap oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (Widget.canUpdate(oldWidget.child, widget.child)) {
      _incomingChild = widget.child;
      if (!_swapping) {
        _outgoingChild = widget.child;
      }
      return;
    }
    if (reduceMotion(context)) {
      _controller.stop();
      _controller.value = 1.0;
      _swapping = false;
      _outgoingChild = widget.child;
      _incomingChild = widget.child;
      return;
    }
    if (_swapping && _controller.value < _split) {
      _incomingChild = widget.child;
      return;
    }
    _outgoingChild = _incomingChild;
    _incomingChild = widget.child;
    _swapping = true;
    _controller.forward(from: 0);
  }

  @override
  void dispose() {
    _controller.removeStatusListener(_handleStatus);
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final content = AnimatedBuilder(
      animation: _controller,
      builder: (context, _) {
        if (!_swapping || _controller.value >= 1.0) {
          return _incomingChild;
        }
        final t = _controller.value;
        if (t < _split) {
          final u = (t / _split).clamp(0.0, 1.0);
          final exit = SpringCurve.fastEffects.transform(u).clamp(0.0, 1.0);
          final opacity = (1.0 - exit).clamp(0.0, 1.0);
          Widget outgoing = IgnorePointer(
            child: Opacity(opacity: opacity, child: _outgoingChild),
          );
          if (widget.exitScale != 1.0) {
            final scale = math.max(
              0.0,
              1.0 + (widget.exitScale - 1.0) * exit,
            );
            outgoing = Transform.scale(scale: scale, child: outgoing);
          }
          if (!widget.animateSize) {
            return outgoing;
          }
          // Keep the incoming child invisible during exit so AnimatedSize
          // starts tracking the target height immediately without text ghosting,
          // while keeping the exiting child aligned to widget.alignment.
          return Stack(
            clipBehavior: widget.clipBehavior,
            alignment: widget.alignment,
            children: <Widget>[
              IgnorePointer(
                child: Opacity(opacity: 0.0, child: _incomingChild),
              ),
              Positioned.fill(
                child: OverflowBox(
                  minWidth: 0,
                  minHeight: 0,
                  maxHeight: double.infinity,
                  alignment: widget.alignment,
                  child: outgoing,
                ),
              ),
            ],
          );
        }
        final u = ((t - _split) / (1.0 - _split)).clamp(0.0, 1.0);
        final fade = SpringCurve.defaultEffects.transform(u).clamp(0.0, 1.0);
        final spatial = SpringCurve.fastSpatial.transform(u);
        Widget child = Opacity(opacity: fade, child: _incomingChild);
        if (widget.enterOffset != Offset.zero) {
          child = Transform.translate(
            offset: Offset(
              widget.enterOffset.dx * (1.0 - spatial),
              widget.enterOffset.dy * (1.0 - spatial),
            ),
            child: child,
          );
        }
        if (widget.enterScale != 1.0) {
          final scale = math.max(
            0.0,
            widget.enterScale + (1.0 - widget.enterScale) * spatial,
          );
          child = Transform.scale(scale: scale, child: child);
        }
        return child;
      },
    );
    if (!widget.animateSize) {
      return content;
    }
    return AnimatedSize(
      duration: springDuration(context, SpringCurve.defaultSpatial),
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
    required this.child,
    required this.enter,
    required this.exit,
    required this.enterCurve,
    required this.exitSpring,
  }) : animation = Listenable.merge(<Listenable>[enter, exit]),
       exitCurve = exitSpring;

  final ValueKey<int> key;
  Widget child;
  final AnimationController enter;
  final AnimationController exit;
  final Curve enterCurve;
  final SpringCurve exitSpring;
  final Listenable animation;
  final Curve exitCurve;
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

/// Plays [curve] over [stretch] times its natural length, so a spring that
/// settles early in the timeline keeps its own shape.
class _StretchedCurve extends Curve {
  const _StretchedCurve(this.curve, this.stretch);

  final Curve curve;
  final double stretch;

  @override
  double transformInternal(double t) =>
      curve.transform((t * stretch).clamp(0.0, 1.0));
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
  });

  final bool visible;
  final Widget child;
  final AlignmentGeometry alignment;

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
      setState(() {
        _cachedChild = null;
      });
    }
  }

  @override
  void didUpdateWidget(covariant AnimatedReveal oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.visible) {
      _cachedChild = widget.child;
    }
    if (widget.visible != oldWidget.visible) {
      if (widget.visible) {
        _controller.duration = springDuration(
          context,
          SpringCurve.defaultSpatial,
        );
        _controller.forward();
      } else {
        _controller.duration = springDuration(
          context,
          SpringCurve.defaultEffects,
        );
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
        if (!widget.visible && _controller.isDismissed) {
          return const SizedBox.shrink();
        }
        final sizeFactor = _sizeAnimation.value.clamp(0.0, 1.0);
        final fadeFactor = _fadeAnimation.value.clamp(0.0, 1.0);
        final activeChild =
            widget.visible ? widget.child : (_cachedChild ?? widget.child);
        return ClipRect(
          child: Align(
            alignment: widget.alignment,
            heightFactor: sizeFactor,
            child: IgnorePointer(
              ignoring: !widget.visible,
              child: Opacity(opacity: fadeFactor, child: activeChild),
            ),
          ),
        );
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

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (widget.pulse > 0 && widget.pulse != _lastStartedPulse) {
      _lastStartedPulse = widget.pulse;
      _startPulse(reduce: reduceMotion(context));
    }
  }

  @override
  void didUpdateWidget(covariant HighlightPulse oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.pulse != oldWidget.pulse && widget.pulse > 0) {
      _lastStartedPulse = widget.pulse;
      _startPulse(reduce: reduceMotion(context));
    }
  }

  void _startPulse({required bool reduce}) {
    if (reduce) {
      _controller.stop();
      _controller.value = 0;
      return;
    }
    _controller.duration = widget.delay + _activeDuration;
    _controller.forward(from: 0);
  }

  double _intensity() {
    if (widget.pulse <= 0 || !_controller.isAnimating) {
      return 0;
    }
    final totalMicros =
        (_controller.duration ?? _activeDuration).inMicroseconds;
    if (totalMicros <= 0) {
      return 0;
    }
    final delayRatio =
        (widget.delay.inMicroseconds / totalMicros).clamp(0.0, 0.9);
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
    return (1.0 - Curves.easeOutCubic.transform((u - 0.42) / 0.58))
        .clamp(0.0, 1.0);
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
