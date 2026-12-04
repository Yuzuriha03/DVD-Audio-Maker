import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../theme/app_theme.dart';
import 'motion.dart';

/// One destination of [ExpressiveNavigationBar].
class ExpressiveDestination {
  const ExpressiveDestination({
    required this.icon,
    required this.selectedIcon,
    required this.label,
    this.enabled = true,
    this.decorate,
  });

  final IconData icon;
  final IconData selectedIcon;
  final String label;
  final bool enabled;

  /// Wraps the icon, for example with a badge.
  final Widget Function(Widget icon)? decorate;
}

/// Material 3 Expressive navigation bar.
///
/// The active indicator stretches open from the icon's center on a fast
/// spatial spring (with overshoot), the icon swaps to its filled form with a
/// spring pop, and the label weight follows an effects spring.
class ExpressiveNavigationBar extends StatelessWidget {
  const ExpressiveNavigationBar({
    super.key,
    required this.selectedIndex,
    required this.destinations,
    required this.onSelected,
  });

  final int selectedIndex;
  final List<ExpressiveDestination> destinations;
  final ValueChanged<int> onSelected;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Material(
      color: scheme.surfaceContainer,
      child: SafeArea(
        top: false,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 76),
          child: Row(
            children: <Widget>[
              for (var index = 0; index < destinations.length; index++)
                Expanded(
                  child: _NavItem(
                    destination: destinations[index],
                    selected: index == selectedIndex,
                    onTap: () => onSelected(index),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class _NavItem extends StatelessWidget {
  const _NavItem({
    required this.destination,
    required this.selected,
    required this.onTap,
  });

  final ExpressiveDestination destination;
  final bool selected;
  final VoidCallback onTap;

  static const double _indicatorWidth = 56;
  static const double _indicatorHeight = 32;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final enabled = destination.enabled;
    final iconColor = selected
        ? scheme.onSecondaryContainer
        : scheme.onSurfaceVariant;
    Widget icon = Icon(
      selected ? destination.selectedIcon : destination.icon,
      key: ValueKey<bool>(selected),
      color: iconColor,
    );
    icon = SpringBounce(trigger: selected, from: 0.7, child: icon);
    if (destination.decorate != null) {
      icon = destination.decorate!(icon);
    }

    return Semantics(
      container: true,
      button: true,
      selected: selected,
      enabled: enabled,
      label: destination.label,
      excludeSemantics: true,
      child: Opacity(
        opacity: enabled ? 1 : 0.38,
        child: InkResponse(
          onTap: enabled
              ? () {
                  if (!selected) {
                    HapticFeedback.selectionClick();
                  }
                  onTap();
                }
              : null,
          radius: 40,
          highlightShape: BoxShape.rectangle,
          customBorder: const StadiumBorder(),
          child: Padding(
            padding: const EdgeInsets.fromLTRB(4, 12, 4, 14),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                SizedBox(
                  height: _indicatorHeight,
                  width: _indicatorWidth + 16,
                  child: Stack(
                    alignment: Alignment.center,
                    clipBehavior: Clip.none,
                    children: <Widget>[
                      SpringValue(
                        value: selected ? 1 : 0,
                        spring: SpringCurve.fastSpatial,
                        builder: (context, open, child) => Opacity(
                          opacity: open.clamp(0.0, 1.0),
                          child: Container(
                            width: _indicatorWidth * open.clamp(0.0, 1.25),
                            height: _indicatorHeight,
                            decoration: BoxDecoration(
                              color: scheme.secondaryContainer,
                              borderRadius: BorderRadius.circular(
                                _indicatorHeight / 2,
                              ),
                            ),
                          ),
                        ),
                      ),
                      icon,
                    ],
                  ),
                ),
                const SizedBox(height: 4),
                AnimatedDefaultTextStyle(
                  duration: springDuration(context, SpringCurve.defaultEffects),
                  curve: SpringCurve.defaultEffects,
                  style: (theme.textTheme.labelMedium ?? const TextStyle())
                      .copyWith(
                        color: selected
                            ? scheme.onSurface
                            : scheme.onSurfaceVariant,
                        fontWeight: selected
                            ? FontWeight.w700
                            : FontWeight.w500,
                      ),
                  child: Text(
                    destination.label,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    textAlign: TextAlign.center,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// Material 3 Expressive floating action button for the primary action.
///
/// * Press: the shape squares off and the button squishes slightly on a fast
///   spatial spring, then springs back.
/// * Extend/collapse: the label stretches open or closed on a spatial spring.
/// * Show/hide: scales and slides in on a spatial spring; leaving takes the
///   slow spatial spring so the button travels out over many frames instead of
///   blinking away.
class ExpressiveFab extends StatefulWidget {
  const ExpressiveFab({
    super.key,
    required this.icon,
    required this.label,
    required this.onPressed,
    this.extended = true,
    this.visible = true,
    this.showLabel = true,
  });

  final Widget icon;
  final String label;
  final VoidCallback? onPressed;
  final bool extended;
  final bool visible;

  /// When false the label is never shown (icon-only button), but it remains
  /// the accessible name.
  final bool showLabel;

  @override
  State<ExpressiveFab> createState() => _ExpressiveFabState();
}

class _ExpressiveFabState extends State<ExpressiveFab> {
  /// How far the button travels down while it leaves or enters.
  static const double _travel = 24;

  bool _pressed = false;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final enabled = widget.onPressed != null && widget.visible;
    final showLabel = widget.showLabel && widget.extended;
    final reduced = reduceMotion(context);

    final button = SpringValue(
      value: _pressed ? 12 : 20,
      spring: SpringCurve.fastSpatial,
      builder: (context, radius, child) => Material(
        color: scheme.primary,
        elevation: _pressed ? 1 : 3,
        shadowColor: scheme.shadow,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(radius.clamp(4.0, 32.0)),
        ),
        clipBehavior: Clip.antiAlias,
        child: child,
      ),
      child: InkWell(
        onTap: enabled ? widget.onPressed : null,
        onHighlightChanged: (value) => setState(() => _pressed = value),
        child: ConstrainedBox(
          constraints: const BoxConstraints(minWidth: 64, minHeight: 64),
          child: Padding(
            padding: EdgeInsets.symmetric(horizontal: showLabel ? 22 : 20),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                IconTheme.merge(
                  data: IconThemeData(color: scheme.onPrimary, size: 28),
                  child: widget.icon,
                ),
                AnimatedSize(
                  duration: springDuration(context, SpringCurve.defaultSpatial),
                  curve: SpringCurve.defaultSpatial,
                  alignment: AlignmentDirectional.centerStart,
                  child: showLabel
                      ? Padding(
                          padding: const EdgeInsetsDirectional.only(start: 12),
                          child: Text(
                            widget.label,
                            maxLines: 1,
                            softWrap: false,
                            style: theme.textTheme.titleMedium?.copyWith(
                              color: scheme.onPrimary,
                              fontWeight: FontWeight.w700,
                            ),
                          ),
                        )
                      : const SizedBox.shrink(),
                ),
              ],
            ),
          ),
        ),
      ),
    );

    return Semantics(
      button: true,
      enabled: enabled,
      label: widget.label,
      excludeSemantics: !showLabel,
      child: IgnorePointer(
        ignoring: !widget.visible,
        child: SpringValue(
          value: widget.visible ? 1 : 0,
          // A fast effects spring drops most of the fade in the first few
          // frames, which reads as the button blinking out; the slow spatial
          // spring spreads the exit over the frames the slide needs.
          spring: widget.visible
              ? SpringCurve.defaultSpatial
              : SpringCurve.slowSpatial,
          builder: (context, shown, child) {
            final gone = 1 - shown.clamp(0.0, 1.0);
            return Transform.translate(
              offset: reduced ? Offset.zero : Offset(0, _travel * gone),
              child: Transform.scale(
                scale: reduced
                    ? (widget.visible ? 1 : 0)
                    : shown.clamp(0.0, 1.2),
                child: Opacity(opacity: shown.clamp(0.0, 1.0), child: child),
              ),
            );
          },
          child: SpringValue(
            value: _pressed ? 0.94 : 1,
            spring: SpringCurve.fastSpatial,
            builder: (context, squish, child) =>
                Transform.scale(scale: squish, child: child),
            child: button,
          ),
        ),
      ),
    );
  }
}
