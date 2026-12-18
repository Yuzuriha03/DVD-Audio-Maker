import 'dart:math' as math;
import 'dart:ui' show lerpDouble;

import 'package:material_ui/material_ui.dart';

import '../../theme/app_theme.dart';
import 'motion.dart';

/// Collapsing page header shared by top-level tabs and pushed secondary pages.
///
/// Expanded: a bold editorial title with an optional supporting description
/// underneath. While scrolling, the title glides continuously into the pinned
/// toolbar row (alongside any leading back button) and interpolates its
/// tracking and weight smoothly.
class PageHeader extends StatelessWidget {
  const PageHeader({
    super.key,
    required this.title,
    this.subtitle,
    required this.background,
    this.leading,
    this.implyLeading = false,
    this.actions = const <Widget>[],
  });

  final String title;
  final String? subtitle;
  final Color background;
  final Widget? leading;
  final bool implyLeading;
  final List<Widget> actions;

  /// Scroll distance over which the title morph completes, for snapping.
  static double collapseRange(
    BuildContext context, {
    bool hasSubtitle = true,
    bool hasLeading = false,
  }) => _HeaderMetrics.of(
    context,
    hasSubtitle: hasSubtitle,
    hasLeading: hasLeading,
  ).morphDistance;

  /// Lets a partly collapsed [PageHeader] settle fully open or collapsed when
  /// the user lets go, instead of stopping half-shrunk.
  static bool snapScrollEnd(
    BuildContext context,
    ScrollEndNotification notification, {
    bool hasSubtitle = true,
    bool hasLeading = false,
  }) {
    final metrics = notification.metrics;
    if (notification.depth != 0 || metrics.axis != Axis.vertical) {
      return false;
    }
    final range = collapseRange(
      context,
      hasSubtitle: hasSubtitle,
      hasLeading: hasLeading,
    );
    final pixels = metrics.pixels;
    if (pixels <= 0.5 || pixels >= range - 0.5) {
      return false;
    }
    final target = pixels < range / 2
        ? 0.0
        : math.min(range, metrics.maxScrollExtent);
    final scrollContext = notification.context;
    if (scrollContext == null) {
      return false;
    }
    final position = Scrollable.maybeOf(scrollContext)?.position;
    final duration = springDuration(context, SpringCurve.defaultEffects) * 2;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!scrollContext.mounted || position == null || !position.hasPixels) {
        return;
      }
      if (duration == Duration.zero) {
        position.jumpTo(target);
      } else {
        position.animateTo(
          target,
          duration: duration,
          curve: SpringCurve.defaultEffects,
        );
      }
    });
    return false;
  }

  @override
  Widget build(BuildContext context) {
    final effectiveLeading =
        leading ??
        (implyLeading &&
                (ModalRoute.of(context)?.impliesAppBarDismissal ?? false)
            ? const BackButton()
            : null);
    final subtitleText = subtitle;
    final hasSubtitle = subtitleText != null && subtitleText.isNotEmpty;
    return SliverPersistentHeader(
      pinned: true,
      delegate: _PageHeaderDelegate(
        title: title,
        subtitle: hasSubtitle ? subtitleText : null,
        background: background,
        leading: effectiveLeading,
        actions: actions,
        metrics: _HeaderMetrics.of(
          context,
          hasSubtitle: hasSubtitle,
          hasLeading: effectiveLeading != null,
        ),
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
    required this.hasSubtitle,
    required this.hasLeading,
  });

  factory _HeaderMetrics.of(
    BuildContext context, {
    required bool hasSubtitle,
    required bool hasLeading,
  }) {
    final media = MediaQuery.of(context);
    final text = Theme.of(context).textTheme;
    final large = text.headlineLarge ?? const TextStyle(fontSize: 32);
    final small = text.titleLarge ?? const TextStyle(fontSize: 22);
    final subtitle = text.bodyMedium ?? const TextStyle(fontSize: 14);

    return _HeaderMetrics(
      topPadding: media.padding.top,
      largeStyle: large,
      smallStyle: small,
      subtitleStyle: subtitle,
      largeHeight: _lineHeight(large, media.textScaler),
      subtitleHeight: hasSubtitle ? _lineHeight(subtitle, media.textScaler) : 0,
      textScaler: media.textScaler,
      hasSubtitle: hasSubtitle,
      hasLeading: hasLeading,
    );
  }

  static final Map<(TextStyle, TextScaler), double> _lineHeightCache =
      <(TextStyle, TextScaler), double>{};

  static double _lineHeight(TextStyle style, TextScaler textScaler) {
    final key = (style, textScaler);
    final cached = _lineHeightCache[key];
    if (cached != null) {
      return cached;
    }
    final painter = TextPainter(
      text: TextSpan(text: 'Hg基', style: style),
      textDirection: TextDirection.ltr,
      textScaler: textScaler,
      maxLines: 1,
    )..layout();
    final height = painter.height;
    painter.dispose();
    if (_lineHeightCache.length >= 32) {
      _lineHeightCache.clear();
    }
    _lineHeightCache[key] = height;
    return height;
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
  final bool hasSubtitle;
  final bool hasLeading;

  double get toolbarHeight =>
      math.max(toolbar, largeHeight * collapsedScale + 8);

  double get minExtent => topPadding + toolbarHeight;

  double get maxExtent {
    final subtitlePart = hasSubtitle ? gap + subtitleHeight : 0.0;
    final leadingOrTop = hasLeading ? toolbarHeight + 2 : top;
    return math.max(
      minExtent,
      topPadding + leadingOrTop + largeHeight + subtitlePart + bottom,
    );
  }

  /// Extra scroll past the header's own shrink over which the title keeps
  /// scaling, so the morph tracks the finger instead of snapping.
  static const double morphTail = 56;

  /// Scroll distance for the whole title morph. A pinned header reports
  /// shrink offsets up to [maxExtent], which bounds the distance.
  double get morphDistance {
    // A second-row title must reach the toolbar before the sliver pins.
    // Only a title that already fits there can keep scaling after pinning.
    final shrink = maxExtent - minExtent;
    if (hasLeading || top + largeHeight > toolbarHeight) {
      return shrink;
    }
    return math.min(maxExtent, shrink + morphTail);
  }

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
      other.textScaler == textScaler &&
      other.hasSubtitle == hasSubtitle &&
      other.hasLeading == hasLeading;

  @override
  int get hashCode => Object.hash(
    topPadding,
    largeStyle,
    smallStyle,
    subtitleStyle,
    largeHeight,
    subtitleHeight,
    textScaler,
    hasSubtitle,
    hasLeading,
  );
}

class _PageHeaderDelegate extends SliverPersistentHeaderDelegate {
  _PageHeaderDelegate({
    required this.title,
    required this.subtitle,
    required this.background,
    required this.leading,
    required this.actions,
    required this.metrics,
  });

  final String title;
  final String? subtitle;
  final Color background;
  final Widget? leading;
  final List<Widget> actions;
  final _HeaderMetrics metrics;

  static const double _left = 20;
  static const double _collapsedLeadingLeft = 60;
  static const double _actionSlotWidth = 48;
  static const double _actionsEndMargin = 4;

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
    final direction = Directionality.of(context);
    final mediaPadding = MediaQuery.paddingOf(context);
    final startInset = direction == TextDirection.rtl
        ? mediaPadding.right
        : mediaPadding.left;
    final endInset = direction == TextDirection.rtl
        ? mediaPadding.left
        : mediaPadding.right;
    final distance = metrics.morphDistance;
    final t = distance <= 0 ? 1.0 : (shrinkOffset / distance).clamp(0.0, 1.0);
    // Ease the scroll fraction so the morph starts and lands softly.
    final eased = Curves.easeInOut.transform(t);

    final scale = lerpDouble(1, metrics.collapsedScale, eased)!;
    final top = metrics.topPadding;
    final expandedTitleTop = metrics.hasLeading
        ? top + metrics.toolbarHeight + 2
        : top + _HeaderMetrics.top;
    final collapsedTitleTop =
        top + (metrics.toolbarHeight - metrics.largeHeight * scale) / 2;
    final titleTop = lerpDouble(expandedTitleTop, collapsedTitleTop, eased)!;
    final titleLeft =
        startInset +
        (metrics.hasLeading
            ? lerpDouble(
                _left,
                _collapsedLeadingLeft,
                Curves.easeOut.transform(t),
              )!
            : _left);
    final subtitleTop =
        titleTop + metrics.largeHeight * scale + _HeaderMetrics.gap;
    // The description leaves over the first ~45% of the morph, before the
    // header reaches its pinned height.
    final subtitleOpacity = (1 - t / 0.45).clamp(0.0, 1.0);

    final actionsCenter = metrics.hasLeading
        ? top + metrics.toolbarHeight / 2
        : lerpDouble(
            top + _HeaderMetrics.top + metrics.largeHeight / 2,
            top + metrics.toolbarHeight / 2,
            eased,
          )!;
    final currentStyle = TextStyle.lerp(
      metrics.largeStyle,
      metrics.largeStyle.copyWith(
        fontWeight: metrics.smallStyle.fontWeight,
        letterSpacing: metrics.smallStyle.letterSpacing,
      ),
      eased,
    )!;
    final subtitleText = subtitle;

    return LayoutBuilder(
      builder: (context, constraints) {
        final width = constraints.maxWidth.isFinite
            ? constraints.maxWidth
            : MediaQuery.sizeOf(context).width;
        final safeWidth = math.max(0.0, width - startInset - endInset);
        final actionsReserve = actions.isEmpty
            ? 20.0
            : math.min(
                safeWidth * 0.5,
                actions.length * _actionSlotWidth + _actionsEndMargin + 8,
              );
        // The title scales down around its leading edge while collapsing.
        // Dividing its layout width by scale keeps the painted text spanning
        // the full available width without early truncation or overlapping actions.
        final titleWidth = math.max(
          0.0,
          width - titleLeft - endInset - actionsReserve,
        );
        final layoutTitleWidth = scale > 0 ? titleWidth / scale : titleWidth;
        final showSubtitle =
            subtitleText != null &&
            subtitleOpacity > 0 &&
            safeWidth > _left + actionsReserve + 12;

        final surfaceColor = background == scheme.surfaceContainer
            ? Color.lerp(background, scheme.surfaceContainerHigh, eased)!
            : background;

        return Material(
          color: surfaceColor,
          animationDuration: Duration.zero,
          child: ClipRect(
            child: Stack(
              children: <Widget>[
                if (leading != null)
                  PositionedDirectional(
                    start: startInset + 4,
                    top: top + (metrics.toolbarHeight - 48) / 2,
                    width: 48,
                    height: 48,
                    child: Center(child: leading),
                  ),
                if (showSubtitle)
                  PositionedDirectional(
                    top: subtitleTop,
                    start: startInset + _left,
                    end: endInset + actionsReserve + 12,
                    child: Opacity(
                      opacity: subtitleOpacity,
                      child: Text(
                        subtitleText,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: metrics.subtitleStyle.copyWith(
                          color: scheme.onSurfaceVariant,
                        ),
                      ),
                    ),
                  ),
                PositionedDirectional(
                  top: titleTop,
                  start: titleLeft,
                  width: layoutTitleWidth,
                  child: Transform.scale(
                    scale: scale,
                    alignment: AlignmentDirectional.topStart.resolve(direction),
                    child: Semantics(
                      header: true,
                      child: Text(
                        title,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: currentStyle.copyWith(color: scheme.onSurface),
                      ),
                    ),
                  ),
                ),
                if (actions.isNotEmpty)
                  PositionedDirectional(
                    end: endInset + _actionsEndMargin,
                    top: actionsCenter - 24,
                    height: 48,
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: actions,
                    ),
                  ),
              ],
            ),
          ),
        );
      },
    );
  }

  @override
  bool shouldRebuild(covariant _PageHeaderDelegate oldDelegate) =>
      title != oldDelegate.title ||
      subtitle != oldDelegate.subtitle ||
      background != oldDelegate.background ||
      leading != oldDelegate.leading ||
      actions != oldDelegate.actions ||
      metrics != oldDelegate.metrics;
}
