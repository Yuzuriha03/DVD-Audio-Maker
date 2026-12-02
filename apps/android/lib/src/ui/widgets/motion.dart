import 'dart:math' as math;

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
    if (reduceMotion(context)) {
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
    index = math.min(index, math.max(0, _count - 1));
    final totalMicros = _controller.duration!.inMicroseconds;
    final start = (widget.step.inMicroseconds * index) / totalMicros;
    final end = math.min(1.0, start + _spring.inMicroseconds / totalMicros);
    final move = CurvedAnimation(
      parent: _controller,
      curve: Interval(start, end, curve: SpringCurve.slowSpatial),
    );
    final fade = CurvedAnimation(
      parent: _controller,
      curve: Interval(
        start,
        math.min(1.0, start + 0.45 * (end - start)),
        curve: SpringCurve.defaultEffects,
      ),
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
