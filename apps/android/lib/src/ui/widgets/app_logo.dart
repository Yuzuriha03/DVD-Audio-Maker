import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../theme/app_theme.dart';
import 'motion.dart';

/// Dynamic Google-style rounded-square brand mark for DVD-Audio Maker.
///
/// Mirrors the Android 108dp adaptive launcher icon geometry (flat tonal
/// rounded-square tile + smooth circular optical disc with subtle angled
/// specular reflections and clean spindle cutout + negative-space moat +
/// rounded-square 4-bar equalizer badge) while binding every tone live to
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
  bool _pressed = false;

  void _handleTap() {
    HapticFeedback.selectionClick();
    // Very short taps and accessibility activations may arrive before the
    // first pressed frame. Let the spring start before reversing it.
    _press(true);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) _press(false);
    });
    WidgetsBinding.instance.ensureVisualUpdate();
  }

  void _press(bool value) {
    if (_pressed == value) return;
    setState(() => _pressed = value);
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final dark = scheme.brightness == Brightness.dark;
    final palette = ExpressiveLogoPalette(
      background: dark ? scheme.onPrimary : scheme.surfaceContainerLow,
      disc: scheme.primary,
      ambientLight: dark ? const Color(0x33FFFFFF) : const Color(0x2EFFFFFF),
      ambientShadow: dark ? const Color(0x33001E38) : const Color(0x26001E38),
      sheenTlStart: dark ? const Color(0x99FFFFFF) : const Color(0x8AFFFFFF),
      sheenTlMid: dark ? const Color(0x38C9ECFF) : const Color(0x2EC9ECFF),
      sheenTrStart: dark ? const Color(0x6660E8D8) : const Color(0x5760E8D8),
      sheenTrMid: dark ? const Color(0x2E5CC8FF) : const Color(0x245CC8FF),
      sheenBlStart: dark ? const Color(0x5C7FD8FF) : const Color(0x4D7FD8FF),
      sheenBlMid: dark ? const Color(0x244FA7EE) : const Color(0x1A4FA7EE),
      trackRing: dark ? const Color(0x42FFFFFF) : const Color(0x38FFFFFF),
      hubStart: dark ? const Color(0x7AE4F4FF) : const Color(0x85E4F4FF),
      hubEnd: dark ? const Color(0x338FC9F8) : const Color(0x388FC9F8),
      badge: scheme.tertiary,
      bars: scheme.onTertiary,
      border: scheme.outlineVariant.withAlpha(dark ? 110 : 80),
    );

    Widget logo = CustomPaint(
      size: Size.square(widget.size),
      painter: ExpressiveAppLogoPainter(palette: palette),
    );

    if (widget.interactive) {
      logo = GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTapDown: (_) => _press(true),
        onTapCancel: () => _press(false),
        onTap: _handleTap,
        child: SpringValue(
          value: _pressed && !reduceMotion(context) ? 0.94 : 1.0,
          spring: SpringCurve.fastSpatial,
          builder: (context, scale, child) =>
              Transform.scale(scale: scale, child: child),
          child: logo,
        ),
      );
    }

    if (widget.semanticLabel != null && widget.semanticLabel!.isNotEmpty) {
      logo = Semantics(
        image: true,
        button: widget.interactive,
        onTap: widget.interactive ? _handleTap : null,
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
    required this.disc,
    required this.ambientLight,
    required this.ambientShadow,
    required this.sheenTlStart,
    required this.sheenTlMid,
    required this.sheenTrStart,
    required this.sheenTrMid,
    required this.sheenBlStart,
    required this.sheenBlMid,
    required this.trackRing,
    required this.hubStart,
    required this.hubEnd,
    required this.badge,
    required this.bars,
    required this.border,
  });

  final Color background;
  final Color disc;
  final Color ambientLight;
  final Color ambientShadow;
  final Color sheenTlStart;
  final Color sheenTlMid;
  final Color sheenTrStart;
  final Color sheenTrMid;
  final Color sheenBlStart;
  final Color sheenBlMid;
  final Color trackRing;
  final Color hubStart;
  final Color hubEnd;
  final Color badge;
  final Color bars;
  final Color border;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is ExpressiveLogoPalette &&
          other.background == background &&
          other.disc == disc &&
          other.ambientLight == ambientLight &&
          other.ambientShadow == ambientShadow &&
          other.sheenTlStart == sheenTlStart &&
          other.sheenTlMid == sheenTlMid &&
          other.sheenTrStart == sheenTrStart &&
          other.sheenTrMid == sheenTrMid &&
          other.sheenBlStart == sheenBlStart &&
          other.sheenBlMid == sheenBlMid &&
          other.trackRing == trackRing &&
          other.hubStart == hubStart &&
          other.hubEnd == hubEnd &&
          other.badge == badge &&
          other.bars == bars &&
          other.border == border;

  @override
  int get hashCode => Object.hash(
    background,
    disc,
    ambientLight,
    ambientShadow,
    sheenTlStart,
    sheenTlMid,
    sheenTrStart,
    sheenTrMid,
    sheenBlStart,
    sheenBlMid,
    trackRing,
    hubStart,
    hubEnd,
    badge,
    bars,
    border,
  );
}

class ExpressiveAppLogoPainter extends CustomPainter {
  const ExpressiveAppLogoPainter({required this.palette});

  final ExpressiveLogoPalette palette;

  // Center 72dp window of the 108dp Android adaptive icon viewport ([18..90]).
  static const double _cropMin = 18.0;
  static const double _cropSpan = 72.0;
  static const double _discCx = 54.0;
  static const double _discCy = 54.0;
  static const double _discR = 24.5;
  static const double _spindleR = 6.0;
  static const double _hubR = 9.75;
  static const double _trackOutR = 17.43;
  static const double _trackInR = 17.05;

  static const List<List<double>> _barRects = <List<double>>[
    <double>[62.50, 65.80, 64.70, 72.20],
    <double>[66.10, 63.00, 68.30, 75.00],
    <double>[69.70, 64.50, 71.90, 73.50],
    <double>[73.30, 66.20, 75.50, 71.80],
  ];

  @override
  void paint(Canvas canvas, Size size) {
    final side = size.shortestSide;
    final tileRect = Offset.zero & Size.square(side);
    final tileRRect = RRect.fromRectAndRadius(
      tileRect,
      Radius.circular(side * 0.26),
    );

    final scale = side / _cropSpan;
    Offset map(double x, double y) =>
        Offset((x - _cropMin) * scale, (y - _cropMin) * scale);

    Rect mapRect(double l, double t, double r, double b) => Rect.fromLTRB(
      (l - _cropMin) * scale,
      (t - _cropMin) * scale,
      (r - _cropMin) * scale,
      (b - _cropMin) * scale,
    );

    canvas.save();
    canvas.clipRRect(tileRRect);

    // 1. Flat tonal rounded-square background
    canvas.drawRect(tileRect, Paint()..color = palette.background);

    // 2. Smooth circular optical disc minus clean center spindle hole & moat
    final moatRRect = RRect.fromRectAndRadius(
      mapRect(57.0, 57.0, 81.0, 81.0),
      Radius.circular(8.2 * scale),
    );
    final moatPath = Path()..addRRect(moatRRect);
    final discCenter = map(_discCx, _discCy);
    final outerDiscPath = Path()
      ..addOval(Rect.fromCircle(center: discCenter, radius: _discR * scale));
    final spindleHolePath = Path()
      ..addOval(
        Rect.fromCircle(center: discCenter, radius: _spindleR * scale),
      );

    final discPath = Path.combine(
      PathOperation.difference,
      Path.combine(PathOperation.difference, outerDiscPath, spindleHolePath),
      moatPath,
    );
    canvas.drawPath(discPath, Paint()..color = palette.disc);

    // 2b. Windows-matched optical reflections, track ring, and clamping hub
    // clipped strictly to the disc silhouette (no strokes, crisp moat gap).
    canvas.save();
    canvas.clipPath(discPath);
    canvas.drawPath(
      discPath,
      Paint()
        ..shader = ui.Gradient.linear(
          map(39.94, 31.77),
          map(68.06, 76.23),
          <Color>[
            palette.ambientLight,
            const Color(0x00FFFFFF),
            palette.ambientShadow,
          ],
          const <double>[0.0, 0.42, 1.0],
        ),
    );
    final outerRect = Rect.fromCircle(
      center: discCenter,
      radius: _discR * scale,
    );
    void paintWedge(
      double startDeg,
      double endDeg,
      Offset gradStart,
      Offset gradEnd,
      Color c0,
      Color cMid,
      Color cEnd,
    ) {
      final startRad = startDeg * math.pi / 180.0;
      final sweepRad = (endDeg - startDeg) * math.pi / 180.0;
      final wedge = Path()
        ..moveTo(discCenter.dx, discCenter.dy)
        ..arcTo(outerRect, startRad, sweepRad, false)
        ..close();
      canvas.drawPath(
        wedge,
        Paint()
          ..shader = ui.Gradient.linear(
            gradStart,
            gradEnd,
            <Color>[c0, cMid, cEnd],
            const <double>[0.0, 0.55, 1.0],
          ),
      );
    }

    paintWedge(
      195.01,
      257.99,
      map(34.26, 36.53),
      map(55.59, 55.59),
      palette.sheenTlStart,
      palette.sheenTlMid,
      const Color(0x0088CEFF),
    );
    paintWedge(
      289.99,
      344.99,
      map(72.83, 38.35),
      map(54.00, 54.00),
      palette.sheenTrStart,
      palette.sheenTrMid,
      const Color(0x00FFFFFF),
    );
    paintWedge(
      105.01,
      162.00,
      map(37.21, 71.69),
      map(54.00, 54.00),
      palette.sheenBlStart,
      palette.sheenBlMid,
      const Color(0x00FFFFFF),
    );

    final trackPath = Path()
      ..fillType = PathFillType.evenOdd
      ..addOval(Rect.fromCircle(center: discCenter, radius: _trackOutR * scale))
      ..addOval(Rect.fromCircle(center: discCenter, radius: _trackInR * scale));
    canvas.drawPath(trackPath, Paint()..color = palette.trackRing);

    final hubPath = Path()
      ..fillType = PathFillType.evenOdd
      ..addOval(Rect.fromCircle(center: discCenter, radius: _hubR * scale))
      ..addOval(Rect.fromCircle(center: discCenter, radius: _spindleR * scale));
    canvas.drawPath(
      hubPath,
      Paint()
        ..shader = ui.Gradient.linear(
          map(47.19, 45.61),
          map(60.81, 62.39),
          <Color>[palette.hubStart, palette.hubEnd],
        ),
    );
    canvas.restore();

    // 3. Rounded-square audio equalizer badge
    final badgeRRect = RRect.fromRectAndRadius(
      mapRect(59.0, 59.0, 79.0, 79.0),
      Radius.circular(6.2 * scale),
    );
    canvas.drawRRect(badgeRRect, Paint()..color = palette.badge);

    // 4. Four crisp vertical pill equalizer bars
    final barPaint = Paint()..color = palette.bars;
    final barRadius = Radius.circular(1.1 * scale);
    for (final rect in _barRects) {
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          mapRect(rect[0], rect[1], rect[2], rect[3]),
          barRadius,
        ),
        barPaint,
      );
    }

    canvas.restore();

    // Crisp hairline border so the rounded-square tile separates cleanly from cards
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
