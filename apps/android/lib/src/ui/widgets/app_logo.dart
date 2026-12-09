import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'motion.dart';

/// Dynamic Material 3 Expressive brand mark for DVD-Audio Maker.
///
/// Mirrors the Android 108dp adaptive launcher icon geometry (12-lobed
/// `cookie12Sided` optical disc + optical specular arcs + negative-space moat +
/// stadium audio-waveform capsule) while binding every tone live to
/// [ThemeData.colorScheme] so the emblem updates instantaneously with 5-seed
/// Material You wallpaper changes, light/dark mode, and the Dynamic Color
/// toggle.
class ExpressiveAppLogo extends StatefulWidget {
  const ExpressiveAppLogo({
    super.key,
    this.size = 96,
    this.semanticLabel,
    this.interactive = false,
  });

  final double size;
  final String? semanticLabel;
  final bool interactive;

  @override
  State<ExpressiveAppLogo> createState() => _ExpressiveAppLogoState();
}

class _ExpressiveAppLogoState extends State<ExpressiveAppLogo> {
  int _bounceTick = 0;

  void _handleTap() {
    HapticFeedback.selectionClick();
    setState(() => _bounceTick++);
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final dark = scheme.brightness == Brightness.dark;
    final palette = ExpressiveLogoPalette(
      background: scheme.surfaceContainerLowest,
      halo: scheme.secondaryContainer.withAlpha(dark ? 150 : 180),
      disc: scheme.primary,
      highlight: dark ? scheme.onSurface : scheme.surfaceContainerLowest,
      spindleRing: dark ? scheme.primaryContainer : scheme.onPrimaryContainer,
      pill: dark ? scheme.tertiaryContainer : scheme.onPrimaryContainer,
      wave: dark ? scheme.onTertiaryContainer : scheme.tertiaryFixed,
      border: scheme.outlineVariant.withAlpha(dark ? 120 : 100),
    );

    Widget logo = CustomPaint(
      size: Size.square(widget.size),
      painter: ExpressiveAppLogoPainter(palette: palette),
    );

    if (widget.interactive) {
      logo = SpringBounce(
        trigger: _bounceTick,
        from: _bounceTick == 0 ? 1.0 : 0.88,
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: _handleTap,
          child: logo,
        ),
      );
    }

    if (widget.semanticLabel != null && widget.semanticLabel!.isNotEmpty) {
      logo = Semantics(
        image: true,
        label: widget.semanticLabel,
        excludeSemantics: true,
        child: logo,
      );
    }

    return SizedBox.square(dimension: widget.size, child: logo);
  }
}

@immutable
class ExpressiveLogoPalette {
  const ExpressiveLogoPalette({
    required this.background,
    required this.halo,
    required this.disc,
    required this.highlight,
    required this.spindleRing,
    required this.pill,
    required this.wave,
    required this.border,
  });

  final Color background;
  final Color halo;
  final Color disc;
  final Color highlight;
  final Color spindleRing;
  final Color pill;
  final Color wave;
  final Color border;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is ExpressiveLogoPalette &&
          other.background == background &&
          other.halo == halo &&
          other.disc == disc &&
          other.highlight == highlight &&
          other.spindleRing == spindleRing &&
          other.pill == pill &&
          other.wave == wave &&
          other.border == border;

  @override
  int get hashCode => Object.hash(
    background,
    halo,
    disc,
    highlight,
    spindleRing,
    pill,
    wave,
    border,
  );
}

class ExpressiveAppLogoPainter extends CustomPainter {
  const ExpressiveAppLogoPainter({required this.palette});

  final ExpressiveLogoPalette palette;

  // Center 76dp window of the 108dp Android adaptive icon viewport ([16..92]).
  static const double _cropMin = 16.0;
  static const double _cropSpan = 76.0;
  static const double _discCx = 54.0;
  static const double _discCy = 48.0;
  static const double _discR0 = 23.4;
  static const double _discAmp = 0.95;
  static const int _lobes = 12;

  static const List<Offset> _wavePoints = <Offset>[
    Offset(35.0, 68.5),
    Offset(39.8, 68.5),
    Offset(43.2, 65.0),
    Offset(47.2, 72.0),
    Offset(51.4, 62.9),
    Offset(55.8, 74.1),
    Offset(60.0, 63.4),
    Offset(64.0, 71.4),
    Offset(67.6, 68.5),
    Offset(73.0, 68.5),
  ];

  static Path _cookie12Path({
    required double cx,
    required double cy,
    required double r0,
    required double amp,
    required Offset Function(double x, double y) map,
    int segments = 48,
  }) {
    final path = Path();
    final dTheta = 2.0 * math.pi / segments;

    (double, double, double, double) eval(double theta) {
      final c = math.cos(theta);
      final s = math.sin(theta);
      final r = r0 + amp * math.cos(_lobes * theta);
      final dr = -_lobes * amp * math.sin(_lobes * theta);
      return (cx + r * c, cy + r * s, dr * c - r * s, dr * s + r * c);
    }

    var (x0, y0, dx0, dy0) = eval(0.0);
    final p0 = map(x0, y0);
    path.moveTo(p0.dx, p0.dy);

    for (var i = 0; i < segments; i++) {
      final theta1 = 2.0 * math.pi * ((i + 1) % segments) / segments;
      final (x1, y1, dx1, dy1) = eval(theta1);
      final c1 = map(x0 + (dTheta / 3.0) * dx0, y0 + (dTheta / 3.0) * dy0);
      final c2 = map(x1 - (dTheta / 3.0) * dx1, y1 - (dTheta / 3.0) * dy1);
      final p1 = map(x1, y1);
      path.cubicTo(c1.dx, c1.dy, c2.dx, c2.dy, p1.dx, p1.dy);
      x0 = x1;
      y0 = y1;
      dx0 = dx1;
      dy0 = dy1;
    }
    path.close();
    return path;
  }

  @override
  void paint(Canvas canvas, Size size) {
    final side = size.shortestSide;
    final tileRect = Offset.zero & Size.square(side);
    final tileRRect = RRect.fromRectAndRadius(
      tileRect,
      Radius.circular(side * 0.27),
    );

    final scale = side / _cropSpan;
    Offset map(double x, double y) =>
        Offset((x - _cropMin) * scale, (y - _cropMin) * scale);

    Rect mapRect(double l, double t, double r, double b) =>
        Rect.fromLTRB(
          (l - _cropMin) * scale,
          (t - _cropMin) * scale,
          (r - _cropMin) * scale,
          (b - _cropMin) * scale,
        );

    canvas.save();
    canvas.clipRRect(tileRRect);

    // 1. Tile base + soft 12-lobed ambient halo
    canvas.drawRect(tileRect, Paint()..color = palette.background);
    final haloPath = _cookie12Path(
      cx: 54.0,
      cy: 54.0,
      r0: 38.0,
      amp: 2.1,
      map: map,
    );
    canvas.drawPath(haloPath, Paint()..color = palette.halo);

    // 2. 12-lobed optical disc minus center clamping ring & lower capsule moat
    final moatRRect = RRect.fromRectAndRadius(
      mapRect(26.2, 57.6, 81.8, 79.4),
      Radius.circular(10.9 * scale),
    );
    final moatPath = Path()..addRRect(moatRRect);
    final discCenter = map(_discCx, _discCy);
    final outerSpindlePath = Path()
      ..addOval(Rect.fromCircle(center: discCenter, radius: 8.0 * scale));
    final innerSpindlePath = Path()
      ..addOval(Rect.fromCircle(center: discCenter, radius: 4.0 * scale));

    final rawDisc = _cookie12Path(
      cx: _discCx,
      cy: _discCy,
      r0: _discR0,
      amp: _discAmp,
      map: map,
    );
    final clippedDisc = Path.combine(
      PathOperation.difference,
      Path.combine(PathOperation.difference, rawDisc, outerSpindlePath),
      moatPath,
    );
    canvas.drawPath(clippedDisc, Paint()..color = palette.disc);

    // 3. Center spindle clamping annulus
    final spindleRing = Path.combine(
      PathOperation.difference,
      Path.combine(
        PathOperation.difference,
        outerSpindlePath,
        innerSpindlePath,
      ),
      moatPath,
    );
    canvas.drawPath(spindleRing, Paint()..color = palette.spindleRing);

    // 4. Optical specular reflection arcs
    final arcRect = Rect.fromCircle(center: discCenter, radius: 16.5 * scale);
    final hiPrimary = Paint()
      ..color = palette.highlight.withAlpha(235)
      ..style = PaintingStyle.stroke
      ..strokeCap = StrokeCap.round
      ..strokeWidth = 2.3 * scale;
    canvas.drawArc(
      arcRect,
      -152.0 * math.pi / 180.0,
      48.0 * math.pi / 180.0,
      false,
      hiPrimary,
    );

    final hiSecondary = Paint()
      ..color = palette.highlight.withAlpha(110)
      ..style = PaintingStyle.stroke
      ..strokeCap = StrokeCap.round
      ..strokeWidth = 1.5 * scale;
    canvas.drawArc(
      arcRect,
      -28.0 * math.pi / 180.0,
      40.0 * math.pi / 180.0,
      false,
      hiSecondary,
    );

    // 5. Floating stadium audio-waveform capsule
    final pillRRect = RRect.fromRectAndRadius(
      mapRect(28.5, 60.0, 79.5, 77.0),
      Radius.circular(8.5 * scale),
    );
    canvas.drawRRect(pillRRect, Paint()..color = palette.pill);

    final wavePath = Path();
    for (var i = 0; i < _wavePoints.length; i++) {
      final pt = map(_wavePoints[i].dx, _wavePoints[i].dy);
      if (i == 0) {
        wavePath.moveTo(pt.dx, pt.dy);
      } else {
        wavePath.lineTo(pt.dx, pt.dy);
      }
    }
    canvas.drawPath(
      wavePath,
      Paint()
        ..color = palette.wave
        ..style = PaintingStyle.stroke
        ..strokeCap = StrokeCap.round
        ..strokeJoin = StrokeJoin.round
        ..strokeWidth = 2.9 * scale,
    );

    canvas.restore();

    // Subtle hairline border so the tile stays crisp on any container surface
    canvas.drawRRect(
      tileRRect.deflate(0.5),
      Paint()
        ..color = palette.border
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1.0,
    );
  }

  @override
  bool shouldRepaint(covariant ExpressiveAppLogoPainter oldDelegate) =>
      oldDelegate.palette != palette;
}
