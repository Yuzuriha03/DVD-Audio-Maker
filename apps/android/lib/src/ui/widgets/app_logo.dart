import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'motion.dart';

/// Dynamic Google-style rounded-square brand mark for DVD-Audio Maker.
///
/// Mirrors the Android 108dp adaptive launcher icon geometry (flat tonal
/// rounded-square tile + smooth circular optical disc with clean spindle cutout
/// + negative-space moat + rounded-square 4-bar equalizer badge) while binding
/// every tone live to [ThemeData.colorScheme] so the emblem updates
/// instantaneously with 5-seed Material You wallpaper changes, light/dark mode,
/// and the Dynamic Color toggle.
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
      background: dark ? scheme.onPrimary : scheme.surfaceContainerLow,
      disc: scheme.primary,
      badge: scheme.tertiary,
      bars: scheme.onTertiary,
      border: scheme.outlineVariant.withAlpha(dark ? 110 : 80),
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
    required this.disc,
    required this.badge,
    required this.bars,
    required this.border,
  });

  final Color background;
  final Color disc;
  final Color badge;
  final Color bars;
  final Color border;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is ExpressiveLogoPalette &&
          other.background == background &&
          other.disc == disc &&
          other.badge == badge &&
          other.bars == bars &&
          other.border == border;

  @override
  int get hashCode => Object.hash(background, disc, badge, bars, border);
}

class ExpressiveAppLogoPainter extends CustomPainter {
  const ExpressiveAppLogoPainter({required this.palette});

  final ExpressiveLogoPalette palette;

  // Center 72dp window of the 108dp Android adaptive icon viewport ([18..90]).
  static const double _cropMin = 18.0;
  static const double _cropSpan = 72.0;
  static const double _discCx = 48.0;
  static const double _discCy = 48.0;
  static const double _discR = 22.5;
  static const double _spindleR = 6.5;

  static const List<List<double>> _barRects = <List<double>>[
    <double>[58.75, 63.00, 61.45, 71.00],
    <double>[63.35, 59.50, 66.05, 74.50],
    <double>[67.95, 61.25, 70.65, 72.75],
    <double>[72.55, 63.50, 75.25, 70.50],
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
      mapRect(52.1, 52.1, 81.9, 81.9),
      Radius.circular(9.9 * scale),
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

    // 3. Rounded-square audio equalizer badge
    final badgeRRect = RRect.fromRectAndRadius(
      mapRect(54.5, 54.5, 79.5, 79.5),
      Radius.circular(7.5 * scale),
    );
    canvas.drawRRect(badgeRRect, Paint()..color = palette.badge);

    // 4. Four crisp vertical pill equalizer bars
    final barPaint = Paint()..color = palette.bars;
    final barRadius = Radius.circular(1.35 * scale);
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
