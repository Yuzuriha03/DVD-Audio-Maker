import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../theme/app_theme.dart';
import 'expressive.dart';
import 'motion.dart';

/// One destination of [ExpressiveNavigationBar] and [ExpressiveNavigationRail].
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

/// Material 3 Expressive floating navigation capsule for compact screens.
///
/// Sits elevated in a floating stadium pill above the system navigation inset
/// while the active indicator stretches open on a fast spatial spring.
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
    final capsuleColor = scheme.brightness == Brightness.dark
        ? scheme.surfaceContainerHigh
        : scheme.surfaceBright;
    return SafeArea(
      top: false,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
        child: Material(
          color: capsuleColor,
          elevation: 3,
          shadowColor: scheme.shadow,
          shape: StadiumBorder(
            side: BorderSide(color: scheme.outlineVariant.withAlpha(110)),
          ),
          clipBehavior: Clip.antiAlias,
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 72),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 6),
              child: Row(
                children: <Widget>[
                  for (var index = 0; index < destinations.length; index++)
                    Expanded(
                      child: _NavItem(
                        destination: destinations[index],
                        selected: index == selectedIndex,
                        compact: true,
                        onTap: () => onSelected(index),
                      ),
                    ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Material 3 Expressive navigation rail for medium and expanded layouts.
///
/// Shares the exact spring physics and icon bounce of [ExpressiveNavigationBar],
/// switching seamlessly between collapsed vertical pills (`< 1200dp`) and
/// extended horizontal stadium rows (`>= 1200dp`).
class ExpressiveNavigationRail extends StatelessWidget {
  const ExpressiveNavigationRail({
    super.key,
    required this.selectedIndex,
    required this.destinations,
    required this.onSelected,
    this.leading,
    this.extended = false,
    this.backgroundColor,
  });

  final int selectedIndex;
  final List<ExpressiveDestination> destinations;
  final ValueChanged<int> onSelected;
  final Widget? leading;
  final bool extended;
  final Color? backgroundColor;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Material(
      color: backgroundColor ?? scheme.surfaceContainerHigh,
      child: SafeArea(
        top: true,
        bottom: true,
        right: false,
        child: SizedBox(
          width: extended ? 232 : 92,
          child: Column(
            crossAxisAlignment: extended
                ? CrossAxisAlignment.stretch
                : CrossAxisAlignment.center,
            children: <Widget>[
              if (leading != null)
                Padding(
                  padding: const EdgeInsets.fromLTRB(12, 8, 12, 20),
                  child: Align(
                    alignment: extended
                        ? AlignmentDirectional.centerStart
                        : Alignment.center,
                    child: leading,
                  ),
                ),
              Expanded(
                child: SingleChildScrollView(
                  padding: const EdgeInsets.only(bottom: 16),
                  child: Column(
                    crossAxisAlignment: extended
                        ? CrossAxisAlignment.stretch
                        : CrossAxisAlignment.center,
                    children: <Widget>[
                      for (
                        var index = 0;
                        index < destinations.length;
                        index++
                      ) ...<Widget>[
                        if (index > 0) const SizedBox(height: 6),
                        if (extended)
                          _ExtendedRailItem(
                            destination: destinations[index],
                            selected: index == selectedIndex,
                            onTap: () => onSelected(index),
                          )
                        else
                          SizedBox(
                            width: 84,
                            child: _NavItem(
                              destination: destinations[index],
                              selected: index == selectedIndex,
                              onTap: () => onSelected(index),
                            ),
                          ),
                      ],
                    ],
                  ),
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
    this.compact = false,
  });

  final ExpressiveDestination destination;
  final bool selected;
  final VoidCallback onTap;
  final bool compact;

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
      onTap: enabled ? onTap : null,
      excludeSemantics: true,
      child: Opacity(
        opacity: enabled ? 1 : 0.38,
        child: InkResponse(
          onTap: enabled ? onTap : null,
          radius: 40,
          highlightShape: BoxShape.rectangle,
          customBorder: const StadiumBorder(),
          child: Padding(
            padding: compact
                ? const EdgeInsets.fromLTRB(4, 10, 4, 12)
                : const EdgeInsets.fromLTRB(4, 8, 4, 10),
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

class _ExtendedRailItem extends StatelessWidget {
  const _ExtendedRailItem({
    required this.destination,
    required this.selected,
    required this.onTap,
  });

  final ExpressiveDestination destination;
  final bool selected;
  final VoidCallback onTap;

  static const double _height = 52;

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
      onTap: enabled ? onTap : null,
      excludeSemantics: true,
      child: Opacity(
        opacity: enabled ? 1 : 0.38,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12),
          child: Material(
            type: MaterialType.transparency,
            shape: const StadiumBorder(),
            clipBehavior: Clip.antiAlias,
            child: InkWell(
              onTap: enabled ? onTap : null,
              customBorder: const StadiumBorder(),
              child: SizedBox(
                height: _height,
                child: LayoutBuilder(
                  builder: (context, constraints) => Stack(
                    alignment: Alignment.center,
                    children: <Widget>[
                      SpringValue(
                        value: selected ? 1 : 0,
                        spring: SpringCurve.fastSpatial,
                        builder: (context, open, child) => Opacity(
                          opacity: open.clamp(0.0, 1.0),
                          child: Container(
                            width:
                                constraints.maxWidth * open.clamp(0.0, 1.04),
                            height: _height,
                            decoration: BoxDecoration(
                              color: scheme.secondaryContainer,
                              borderRadius: BorderRadius.circular(_height / 2),
                            ),
                          ),
                        ),
                      ),
                      Padding(
                        padding: const EdgeInsets.symmetric(horizontal: 16),
                        child: Row(
                          children: <Widget>[
                            icon,
                            const SizedBox(width: 12),
                            Expanded(
                              child: AnimatedDefaultTextStyle(
                                duration: springDuration(
                                  context,
                                  SpringCurve.defaultEffects,
                                ),
                                curve: SpringCurve.defaultEffects,
                                style:
                                    (theme.textTheme.labelLarge ??
                                            const TextStyle())
                                        .copyWith(
                                          color: selected
                                              ? scheme.onSecondaryContainer
                                              : scheme.onSurfaceVariant,
                                          fontWeight: selected
                                              ? FontWeight.w700
                                              : FontWeight.w500,
                                        ),
                                child: Text(
                                  destination.label,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                ),
                              ),
                            ),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// One action item inside [ExpressiveFloatingToolbar].
class ExpressiveToolbarAction {
  const ExpressiveToolbarAction({
    required this.icon,
    required this.label,
    required this.onPressed,
    this.selectedIcon,
    this.selected = false,
    this.showLabel = false,
  });

  final IconData icon;
  final IconData? selectedIcon;
  final String label;
  final VoidCallback? onPressed;
  final bool selected;
  final bool showLabel;
}

/// Material 3 Expressive floating toolbar: detached pill-shaped contextual
/// action bar (`60dp` height) with spring-morphing action buttons.
class ExpressiveFloatingToolbar extends StatelessWidget {
  const ExpressiveFloatingToolbar({
    super.key,
    required this.actions,
    this.vibrant = true,
    this.trailing,
  });

  final List<ExpressiveToolbarAction> actions;
  final bool vibrant;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final background = vibrant
        ? scheme.primaryContainer
        : scheme.surfaceContainerHigh;
    return Material(
      color: background,
      elevation: 4,
      shadowColor: scheme.shadow,
      shape: StadiumBorder(
        side: BorderSide(color: scheme.outlineVariant.withAlpha(80)),
      ),
      clipBehavior: Clip.antiAlias,
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 60),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              for (var index = 0; index < actions.length; index++) ...<Widget>[
                if (index > 0) const SizedBox(width: 4),
                _ToolbarActionButton(
                  action: actions[index],
                  vibrant: vibrant,
                ),
              ],
              if (trailing != null) ...<Widget>[
                const SizedBox(width: 6),
                trailing!,
              ],
            ],
          ),
        ),
      ),
    );
  }
}

class _ToolbarActionButton extends StatefulWidget {
  const _ToolbarActionButton({required this.action, required this.vibrant});

  final ExpressiveToolbarAction action;
  final bool vibrant;

  @override
  State<_ToolbarActionButton> createState() => _ToolbarActionButtonState();
}

class _ToolbarActionButtonState extends State<_ToolbarActionButton> {
  bool _pressed = false;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final action = widget.action;
    final enabled = action.onPressed != null;
    final selected = action.selected;
    final reduced = reduceMotion(context);

    void activate() {
      HapticFeedback.selectionClick();
      action.onPressed!();
    }

    final background = !selected
        ? Colors.transparent
        : widget.vibrant
        ? scheme.primary
        : scheme.secondaryContainer;
    final foreground = !enabled
        ? scheme.onSurface.withAlpha(97)
        : selected
        ? (widget.vibrant ? scheme.onPrimary : scheme.onSecondaryContainer)
        : (widget.vibrant
              ? scheme.onPrimaryContainer
              : scheme.onSurfaceVariant);

    return Tooltip(
      message: action.label,
      child: Semantics(
        container: true,
        button: true,
        selected: selected,
        enabled: enabled,
        label: action.label,
        onTap: enabled ? activate : null,
        excludeSemantics: true,
        child: SpringValue(
          value: _pressed && !reduced ? 0.94 : 1.0,
          spring: SpringCurve.fastSpatial,
          builder: (context, squish, child) =>
              Transform.scale(scale: squish, child: child),
          child: SpringValue(
            value: _pressed ? 12.0 : 24.0,
            spring: SpringCurve.fastSpatial,
            builder: (context, radius, child) => TweenAnimationBuilder<Color?>(
              tween: ColorTween(end: background),
              duration: springDuration(context, SpringCurve.defaultEffects),
              curve: SpringCurve.defaultEffects,
              builder: (context, color, child) => Material(
                color: color,
                animationDuration: Duration.zero,
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(radius.clamp(4.0, 24.0)),
                ),
                clipBehavior: Clip.antiAlias,
                child: child,
              ),
              child: child,
            ),
            child: InkWell(
              onTap: enabled ? activate : null,
              onHighlightChanged: enabled
                  ? (value) => setState(() => _pressed = value)
                  : null,
              child: ConstrainedBox(
                constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
                child: Padding(
                  padding: EdgeInsets.symmetric(
                    horizontal: action.showLabel ? 14 : 12,
                  ),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: <Widget>[
                      Icon(
                        selected
                            ? (action.selectedIcon ?? action.icon)
                            : action.icon,
                        size: 20,
                        color: foreground,
                      ),
                      if (action.showLabel) ...<Widget>[
                        const SizedBox(width: 6),
                        Text(
                          action.label,
                          maxLines: 1,
                          softWrap: false,
                          style: theme.textTheme.labelLarge?.copyWith(
                            color: foreground,
                            fontWeight: selected
                                ? FontWeight.w700
                                : FontWeight.w600,
                          ),
                        ),
                      ],
                    ],
                  ),
                ),
              ),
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
/// * Split mode: when [splitMenuItems] is provided alongside [showLabel],
///   renders a primary action segment plus a morphing trailing menu trigger.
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
    this.splitMenuItems,
  });

  final Widget icon;
  final String label;
  final VoidCallback? onPressed;
  final bool extended;
  final bool visible;

  /// When false the label is never shown (icon-only button), but it remains
  /// the accessible name.
  final bool showLabel;
  final List<ExpressiveSplitMenuItem>? splitMenuItems;

  @override
  State<ExpressiveFab> createState() => _ExpressiveFabState();
}

class _ExpressiveFabState extends State<ExpressiveFab> {
  /// How far the button travels down while it leaves or enters.
  static const double _travel = 24;

  final MenuController _menuController = MenuController();
  bool _pressed = false;
  bool _splitPressed = false;
  bool _menuOpen = false;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final enabled = widget.onPressed != null && widget.visible;
    final showLabel = widget.showLabel && widget.extended;
    final splitItems =
        widget.splitMenuItems ?? const <ExpressiveSplitMenuItem>[];
    final hasSplit = showLabel && splitItems.isNotEmpty;
    final menuEnabled = enabled && hasSplit;
    final reduced = reduceMotion(context);

    final label = showLabel
        ? Padding(
            padding: const EdgeInsetsDirectional.only(start: 12),
            child: Text(
              widget.label,
              maxLines: 1,
              softWrap: false,
              overflow: TextOverflow.ellipsis,
              style: theme.textTheme.titleMedium?.copyWith(
                color: scheme.onPrimary,
                fontWeight: FontWeight.w700,
              ),
            ),
          )
        : const SizedBox.shrink();

    final primarySegment = SpringValue(
      value: _pressed && !reduced ? 0.94 : 1.0,
      spring: SpringCurve.fastSpatial,
      builder: (context, squish, child) =>
          Transform.scale(scale: squish, child: child),
      child: SpringValue(
        value: _pressed ? 12.0 : 20.0,
        spring: SpringCurve.fastSpatial,
        builder: (context, outerRadius, child) => SpringValue(
          value: hasSplit ? (_pressed ? 4.0 : 6.0) : (_pressed ? 12.0 : 20.0),
          spring: SpringCurve.fastSpatial,
          builder: (context, innerRadius, child) => Material(
            color: scheme.primary,
            elevation: _pressed ? 1 : 3,
            shadowColor: scheme.shadow,
            shape: RoundedRectangleBorder(
              borderRadius: BorderRadiusDirectional.horizontal(
                start: Radius.circular(outerRadius.clamp(4.0, 32.0)),
                end: Radius.circular(innerRadius.clamp(4.0, 32.0)),
              ),
            ),
            clipBehavior: Clip.antiAlias,
            child: child,
          ),
          child: child,
        ),
        child: InkWell(
          onTap: enabled ? widget.onPressed : null,
          onHighlightChanged: (value) =>
              setState(() => _pressed = enabled && value),
          child: ConstrainedBox(
            constraints: const BoxConstraints(minWidth: 64, minHeight: 64),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 20),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  IconTheme.merge(
                    data: IconThemeData(color: scheme.onPrimary, size: 28),
                    child: widget.icon,
                  ),
                  Flexible(
                    child: reduced
                        ? label
                        : AnimatedSize(
                            duration: SpringCurve.defaultSpatial.duration,
                            curve: SpringCurve.defaultSpatial,
                            alignment: AlignmentDirectional.centerStart,
                            child: label,
                          ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );

    final primaryButton = Semantics(
      container: true,
      button: true,
      enabled: enabled,
      label: widget.label,
      onTap: enabled ? widget.onPressed : null,
      excludeSemantics: true,
      child: primarySegment,
    );
    final splitTrigger = MenuAnchor(
      controller: _menuController,
      onOpen: () => setState(() => _menuOpen = true),
      onClose: () => setState(() => _menuOpen = false),
      menuChildren: <Widget>[
        for (final item in splitItems)
          MenuItemButton(
            leadingIcon: item.icon == null
                ? null
                : Icon(
                    item.icon,
                    color: item.destructive
                        ? scheme.error
                        : scheme.onSurfaceVariant,
                  ),
            onPressed: () {
              HapticFeedback.selectionClick();
              item.onSelected();
            },
            child: Text(
              item.label,
              style: item.destructive
                  ? theme.textTheme.bodyLarge?.copyWith(color: scheme.error)
                  : null,
            ),
          ),
      ],
      builder: (context, controller, child) => Semantics(
        container: true,
        button: true,
        enabled: menuEnabled,
        label: MaterialLocalizations.of(context).showMenuTooltip,
        onTap: menuEnabled ? () => toggleSplitMenu(controller) : null,
        excludeSemantics: true,
        child: SpringValue(
          value: _splitPressed && !reduced ? 0.94 : 1.0,
          spring: SpringCurve.fastSpatial,
          builder: (context, squish, child) =>
              Transform.scale(scale: squish, child: child),
          child: SpringValue(
            value: _menuOpen ? 20.0 : (_splitPressed ? 4.0 : 6.0),
            spring: SpringCurve.fastSpatial,
            builder: (context, innerRadius, child) => SpringValue(
              value: _menuOpen ? 20.0 : (_splitPressed ? 12.0 : 20.0),
              spring: SpringCurve.fastSpatial,
              builder: (context, outerRadius, child) => Material(
                color: scheme.primary,
                elevation: _splitPressed ? 1 : 3,
                shadowColor: scheme.shadow,
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadiusDirectional.horizontal(
                    start: Radius.circular(innerRadius.clamp(4.0, 32.0)),
                    end: Radius.circular(outerRadius.clamp(4.0, 32.0)),
                  ),
                ),
                clipBehavior: Clip.antiAlias,
                child: child,
              ),
              child: child,
            ),
            child: InkWell(
              onTap: menuEnabled ? () => toggleSplitMenu(controller) : null,
              onHighlightChanged: (value) =>
                  setState(() => _splitPressed = menuEnabled && value),
              child: SizedBox(
                width: 48,
                height: 64,
                child: Center(
                  child: SpringValue(
                    value: _menuOpen ? 0.5 : 0.0,
                    spring: SpringCurve.fastSpatial,
                    builder: (context, turns, icon) => Transform.rotate(
                      angle: turns * 2 * math.pi,
                      child: icon,
                    ),
                    child: Icon(
                      Icons.keyboard_arrow_down_rounded,
                      size: 24,
                      color: scheme.onPrimary,
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );

    // Keep the primary segment mounted while the menu grows or retracts.
    final button = Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        Flexible(child: primaryButton),
        SpringValue(
          value: hasSplit ? 1 : 0,
          spring: hasSplit
              ? SpringCurve.defaultSpatial
              : SpringCurve.defaultEffects,
          builder: (context, amount, child) {
            if (amount <= 0) return const SizedBox.shrink();
            return ClipRect(
              clipBehavior: amount < 1 ? Clip.hardEdge : Clip.none,
              child: Align(
                widthFactor: amount.clamp(0.0, 1.0),
                heightFactor: 1,
                alignment: AlignmentDirectional.centerStart,
                child: child,
              ),
            );
          },
          child: ExcludeSemantics(
            excluding: !hasSplit,
            child: Padding(
              padding: const EdgeInsetsDirectional.only(start: 2),
              child: splitTrigger,
            ),
          ),
        ),
      ],
    );

    return ExcludeSemantics(
      excluding: !widget.visible,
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
          child: button,
        ),
      ),
    );
  }
}
