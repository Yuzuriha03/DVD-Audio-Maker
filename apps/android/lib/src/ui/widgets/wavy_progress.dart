import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../theme/app_theme.dart';
import 'motion.dart';

/// Material 3 Expressive wavy circular progress indicator.
///
/// The active arc is drawn as a sine wave that travels while [animating] is
/// true; the track keeps a gap at both ends of the active arc. The wave
/// flattens near 0% and 100% and stays still when animations are reduced.
/// Value changes follow an effects spring.
class WavyCircularProgress extends StatefulWidget {
  const WavyCircularProgress({
    super.key,
    required this.value,
    this.size = 168,
    this.strokeWidth = 12,
    this.amplitude = 3.2,
    this.waves = 11,
    this.color,
    this.trackColor,
    this.animating = true,
    this.semanticsLabel,
    this.semanticsValue,
    this.child,
  });

  /// Progress from 0 to 1.
  final double value;
  final double size;
  final double strokeWidth;
  final double amplitude;

  /// Number of wave crests around the full circle.
  final int waves;
  final Color? color;
  final Color? trackColor;
  final bool animating;
  final String? semanticsLabel;
  final String? semanticsValue;
  final Widget? child;

  @override
  State<WavyCircularProgress> createState() => _WavyCircularProgressState();
}

class _WavyCircularProgressState extends State<WavyCircularProgress>
    with SingleTickerProviderStateMixin {
  late final AnimationController _phase = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1600),
  );

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _sync();
  }

  @override
  void didUpdateWidget(covariant WavyCircularProgress oldWidget) {
    super.didUpdateWidget(oldWidget);
    _sync();
  }

  void _sync() {
    if (reduceMotion(context) || widget.amplitude == 0) {
      _phase.stop();
    } else if (widget.animating && !_phase.isAnimating) {
      _phase.repeat();
    }
  }

  @override
  void dispose() {
    _phase.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final color = widget.color ?? scheme.primary;
    final track = widget.trackColor ?? scheme.secondaryContainer;
    final reduced = reduceMotion(context);
    final target = widget.value.clamp(0.0, 1.0);
    return Semantics(
      label: widget.semanticsLabel,
      value: widget.semanticsValue,
      child: SizedBox.square(
        dimension: widget.size,
        child: TweenAnimationBuilder<double>(
          tween: Tween<double>(begin: reduced ? target : 0.0, end: target),
          duration: springDuration(context, SpringCurve.defaultEffects) * 2,
          curve: SpringCurve.defaultEffects,
          builder: (context, value, child) => RepaintBoundary(
            child: TweenAnimationBuilder<double>(
              tween: Tween(
                end: widget.animating && !reduced ? widget.amplitude : 0.0,
              ),
              duration: springDuration(context, SpringCurve.defaultEffects),
              curve: SpringCurve.defaultEffects,
              onEnd: () {
                if (!widget.animating) _phase.stop();
              },
              builder: (context, amplitude, child) => AnimatedBuilder(
                animation: _phase,
                builder: (context, child) => CustomPaint(
                  painter: _WavyArcPainter(
                    value: reduced ? target : value,
                    phase: _phase.value * 2 * math.pi,
                    color: color,
                    trackColor: track,
                    strokeWidth: widget.strokeWidth,
                    amplitude: reduced ? 0 : amplitude,
                    maxAmplitude: widget.amplitude,
                    waves: widget.waves,
                  ),
                  child: child,
                ),
                child: child,
              ),
              child: child,
            ),
          ),
          child: Center(child: widget.child),
        ),
      ),
    );
  }
}

class _WavyArcPainter extends CustomPainter {
  _WavyArcPainter({
    required this.value,
    required this.phase,
    required this.color,
    required this.trackColor,
    required this.strokeWidth,
    required this.amplitude,
    required this.maxAmplitude,
    required this.waves,
  });

  final double value;
  final double phase;
  final Color color;
  final Color trackColor;
  final double strokeWidth;
  final double amplitude;
  final double maxAmplitude;
  final int waves;

  @override
  void paint(Canvas canvas, Size size) {
    final center = size.center(Offset.zero);
    // Keep the track and gap fixed while cancellation flattens the wave.
    final radius = size.shortestSide / 2 - strokeWidth / 2 - maxAmplitude;
    if (radius <= 0) {
      return;
    }
    const start = -math.pi / 2;
    final sweep = 2 * math.pi * value;
    // Gap between the active arc and the track, in radians.
    final gap = (strokeWidth + 6) / radius;

    final trackPaint = Paint()
      ..color = trackColor
      ..style = PaintingStyle.stroke
      ..strokeWidth = strokeWidth
      ..strokeCap = StrokeCap.round;
    final trackSweep = 2 * math.pi - sweep - 2 * gap;
    if (value <= 0.001) {
      canvas.drawCircle(center, radius, trackPaint);
    } else if (trackSweep > 0) {
      canvas.drawArc(
        Rect.fromCircle(center: center, radius: radius),
        start + sweep + gap,
        trackSweep,
        false,
        trackPaint,
      );
    }
    if (value <= 0.001) {
      return;
    }

    // Flatten the wave as the arc nears empty or full.
    final ramp = math.min(1.0, math.min(value, 1 - value) * 12);
    final amp = amplitude * ramp;
    final steps = math.max(8, (sweep / (2 * math.pi) * 180).ceil());
    final path = Path();
    for (var i = 0; i <= steps; i++) {
      final angle = start + sweep * i / steps;
      final r = radius + amp * math.sin(waves * angle - phase);
      final point = center + Offset(math.cos(angle), math.sin(angle)) * r;
      if (i == 0) {
        path.moveTo(point.dx, point.dy);
      } else {
        path.lineTo(point.dx, point.dy);
      }
    }
    canvas.drawPath(
      path,
      Paint()
        ..color = color
        ..style = PaintingStyle.stroke
        ..strokeWidth = strokeWidth
        ..strokeCap = StrokeCap.round
        ..strokeJoin = StrokeJoin.round,
    );
  }

  @override
  bool shouldRepaint(covariant _WavyArcPainter oldDelegate) =>
      value != oldDelegate.value ||
      phase != oldDelegate.phase ||
      color != oldDelegate.color ||
      trackColor != oldDelegate.trackColor ||
      strokeWidth != oldDelegate.strokeWidth ||
      amplitude != oldDelegate.amplitude ||
      maxAmplitude != oldDelegate.maxAmplitude ||
      waves != oldDelegate.waves;
}
