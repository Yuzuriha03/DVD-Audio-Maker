import 'dart:math' as math;
import 'dart:ui' show lerpDouble;

import 'package:material_ui/material_ui.dart';

/// Collapsing page header for the main tabs.
///
/// Expanded: a large page title with a one-line description underneath and
/// the actions on the title's line. While scrolling, the same title scales
/// down continuously and glides into the pinned top row, the description
/// fades and slides up with it, and the actions move to the row's center.
class PageHeader extends StatelessWidget {
  const PageHeader({
    super.key,
    required this.title,
    required this.subtitle,
    required this.background,
    this.actions = const <Widget>[],
  });

  final String title;
  final String subtitle;
  final Color background;
  final List<Widget> actions;

  /// Scroll distance over which the title morph completes, for snapping.
  static double collapseRange(BuildContext context) =>
      _HeaderMetrics.of(context).morphDistance;

  @override
  Widget build(BuildContext context) {
    return SliverPersistentHeader(
      pinned: true,
      delegate: _PageHeaderDelegate(
        title: title,
        subtitle: subtitle,
        background: background,
        actions: actions,
        metrics: _HeaderMetrics.of(context),
      ),
    );
  }
}

/// Text sizes and extents derived from the theme and the user's font scale.
class _HeaderMetrics {
  _HeaderMetrics({
    required this.topPadding,
    required this.largeStyle,
    required this.smallStyle,
    required this.subtitleStyle,
    required this.largeHeight,
    required this.subtitleHeight,
    required this.textScaler,
  });

  factory _HeaderMetrics.of(BuildContext context) {
    final media = MediaQuery.of(context);
    final text = Theme.of(context).textTheme;
    final large = text.headlineLarge ?? const TextStyle(fontSize: 32);
    final small = text.titleLarge ?? const TextStyle(fontSize: 22);
    final subtitle = text.bodyLarge ?? const TextStyle(fontSize: 16);
    double lineHeight(TextStyle style) {
      final painter = TextPainter(
        text: TextSpan(text: 'Hg基', style: style),
        textDirection: TextDirection.ltr,
        textScaler: media.textScaler,
        maxLines: 1,
      )..layout();
      final height = painter.height;
      painter.dispose();
      return height;
    }

    return _HeaderMetrics(
      topPadding: media.padding.top,
      largeStyle: large,
      smallStyle: small,
      subtitleStyle: subtitle,
      largeHeight: lineHeight(large),
      subtitleHeight: lineHeight(subtitle),
      textScaler: media.textScaler,
    );
  }

  static const double toolbar = 64;
  static const double top = 14;
  static const double gap = 2;
  static const double bottom = 16;

  final double topPadding;
  final TextStyle largeStyle;
  final TextStyle smallStyle;
  final TextStyle subtitleStyle;
  final double largeHeight;
  final double subtitleHeight;
  final TextScaler textScaler;

  double get minExtent => topPadding + toolbar;

  double get maxExtent => math.max(
    minExtent,
    topPadding + top + largeHeight + gap + subtitleHeight + bottom,
  );

  /// Extra scroll past the header's own shrink over which the title keeps
  /// scaling, so the morph tracks the finger instead of snapping.
  static const double morphTail = 56;

  /// Scroll distance for the whole title morph. A pinned header reports
  /// shrink offsets up to [maxExtent], which bounds the distance.
  double get morphDistance =>
      math.min(maxExtent, maxExtent - minExtent + morphTail);

  /// Scale of the title when fully collapsed (small size / large size).
  double get collapsedScale {
    final largeSize = largeStyle.fontSize ?? 32;
    final smallSize = smallStyle.fontSize ?? 22;
    return smallSize / largeSize;
  }

  @override
  bool operator ==(Object other) =>
      other is _HeaderMetrics &&
      other.topPadding == topPadding &&
      other.largeStyle == largeStyle &&
      other.smallStyle == smallStyle &&
      other.subtitleStyle == subtitleStyle &&
      other.largeHeight == largeHeight &&
      other.subtitleHeight == subtitleHeight &&
      other.textScaler == textScaler;

  @override
  int get hashCode => Object.hash(
    topPadding,
    largeStyle,
    smallStyle,
    subtitleStyle,
    largeHeight,
    subtitleHeight,
    textScaler,
  );
}

class _PageHeaderDelegate extends SliverPersistentHeaderDelegate {
  _PageHeaderDelegate({
    required this.title,
    required this.subtitle,
    required this.background,
    required this.actions,
    required this.metrics,
  });

  final String title;
  final String subtitle;
  final Color background;
  final List<Widget> actions;
  final _HeaderMetrics metrics;

  static const double _left = 20;
  static const double _actionsWidth = 60;

  @override
  double get minExtent => metrics.minExtent;

  @override
  double get maxExtent => metrics.maxExtent;

  @override
  Widget build(
    BuildContext context,
    double shrinkOffset,
    bool overlapsContent,
  ) {
    final scheme = Theme.of(context).colorScheme;
    final distance = metrics.morphDistance;
    final t = distance <= 0 ? 1.0 : (shrinkOffset / distance).clamp(0.0, 1.0);
    // Ease the scroll fraction so the morph starts and lands softly.
    final eased = Curves.easeInOutCubic.transform(t);

    final scale = lerpDouble(1, metrics.collapsedScale, eased)!;
    final top = metrics.topPadding;
    // The title's top edge moves from its expanded slot to the position that
    // centers the scaled title in the pinned row.
    final expandedTitleTop = top + _HeaderMetrics.top;
    final collapsedTitleTop =
        top + (_HeaderMetrics.toolbar - metrics.largeHeight * scale) / 2;
    final titleTop = lerpDouble(expandedTitleTop, collapsedTitleTop, eased)!;
    final subtitleTop =
        titleTop + metrics.largeHeight * scale + _HeaderMetrics.gap;
    // The description leaves over the first ~45% of the morph, before the
    // header reaches its pinned height.
    final subtitleOpacity = (1 - t / 0.45).clamp(0.0, 1.0);

    final actionsCenter = lerpDouble(
      top + _HeaderMetrics.top + metrics.largeHeight / 2,
      top + _HeaderMetrics.toolbar / 2,
      eased,
    )!;
    final width = MediaQuery.sizeOf(context).width;
    // The unscaled title may use the full width minus the actions; scaling
    // happens around its leading edge so it never runs under the actions.
    final titleWidth = math.max(0.0, width - _left - _actionsWidth);

    return Material(
      color: background,
      child: ClipRect(
        child: Stack(
          children: <Widget>[
            if (subtitleOpacity > 0)
              Positioned(
                top: subtitleTop,
                left: _left,
                right: _actionsWidth + 12,
                child: Opacity(
                  opacity: subtitleOpacity,
                  child: Text(
                    subtitle,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: metrics.subtitleStyle.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                ),
              ),
            Positioned(
              top: titleTop,
              left: _left,
              width: titleWidth,
              child: Transform.scale(
                scale: scale,
                alignment: AlignmentDirectional.topStart.resolve(
                  Directionality.of(context),
                ),
                child: Semantics(
                  header: true,
                  child: Text(
                    title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: metrics.largeStyle.copyWith(color: scheme.onSurface),
                  ),
                ),
              ),
            ),
            Positioned(
              right: 0,
              top: actionsCenter - 24,
              height: 48,
              child: Row(mainAxisSize: MainAxisSize.min, children: actions),
            ),
          ],
        ),
      ),
    );
  }

  @override
  bool shouldRebuild(covariant _PageHeaderDelegate oldDelegate) =>
      title != oldDelegate.title ||
      subtitle != oldDelegate.subtitle ||
      background != oldDelegate.background ||
      actions != oldDelegate.actions ||
      metrics != oldDelegate.metrics;
}
