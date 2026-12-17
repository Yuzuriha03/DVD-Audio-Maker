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
          animationDuration: Duration.zero,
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
      animationDuration: Duration.zero,
      child: SafeArea(
        top: true,
        bottom: true,
        right: false,
        child: SpringValue(
          value: extended ? 1 : 0,
          child: leading,
          builder: (context, value, leading) {
            final expansion = value.clamp(0.0, 1.0);
            return SizedBox(
              width: 92 + 140 * expansion,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  if (leading != null)
                    Padding(
                      padding: const EdgeInsets.fromLTRB(12, 8, 12, 20),
                      child: Align(
                        alignment: AlignmentDirectional(-expansion, 0),
                        child: leading,
                      ),
                    ),
                  Expanded(
                    child: SingleChildScrollView(
                      padding: const EdgeInsets.only(bottom: 16),
                      child: Column(
                        spacing: 6,
                        children: [
                          for (
                            var index = 0;
                            index < destinations.length;
                            index++
                          )
                            _NavItem(
                              destination: destinations[index],
                              selected: index == selectedIndex,
                              expansion: expansion,
                              onTap: () => onSelected(index),
                            ),
                        ],
                      ),
                    ),
                  ),
                ],
              ),
            );
          },
        ),
      ),
    );
  }
}

/// A single icon, label and semantic target persist as the rail expands.
/// At rest the collapsed indicator is 56 x 32, the extended pill 52 high.
class _NavItem extends StatefulWidget {
  const _NavItem({
    required this.destination,
    required this.selected,
    required this.onTap,
    this.compact = false,
    this.expansion = 0,
  });

  final ExpressiveDestination destination;
  final bool selected;
  final VoidCallback onTap;
  final bool compact;
  final double expansion;

  @override
  State<_NavItem> createState() => _NavItemState();
}

class _NavItemState extends State<_NavItem> {
  int _selectionToken = 0;

  @override
  void didUpdateWidget(_NavItem oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.selected && !oldWidget.selected) {
      _selectionToken++;
    }
  }

  @override
  Widget build(BuildContext context) {
    final destination = widget.destination;
    final selected = widget.selected;
    final enabled = destination.enabled;
    final glyph = selected ? destination.selectedIcon : destination.icon;
    // Keep the selection bounce on the incoming glyph only. An outgoing
    // destination retains its scale while the replacement icon fades in.
    Widget icon = SpringBounce(
      key: ValueKey(glyph),
      trigger: _selectionToken,
      from: 0.7,
      animateOnMount: selected && _selectionToken > 0,
      child: Icon(glyph, size: 24),
    );
    if (!reduceMotion(context) &&
        destination.icon != destination.selectedIcon) {
      icon = AnimatedSwitcher(
        duration: SpringCurve.fastEffects.duration,
        switchInCurve: SpringCurve.fastEffects,
        switchOutCurve: SpringCurve.fastEffects.flipped,
        child: icon,
      );
    }
    if (destination.decorate != null) {
      icon = destination.decorate!(icon);
    }

    final scheme = Theme.of(context).colorScheme;
    return Semantics(
      container: true,
      button: true,
      selected: selected,
      enabled: enabled,
      label: destination.label,
      onTap: enabled ? widget.onTap : null,
      excludeSemantics: true,
      child: AnimatedOpacity(
        opacity: enabled ? 1 : 0.38,
        duration: springDuration(context, SpringCurve.fastEffects),
        curve: SpringCurve.fastEffects,
        child: Padding(
          padding: EdgeInsets.symmetric(
            horizontal: widget.compact ? 0 : 4 + 8 * widget.expansion,
          ),
          child: InkResponse(
            onTap: enabled ? widget.onTap : null,
            radius: 40,
            containedInkWell: !widget.compact,
            highlightShape: BoxShape.rectangle,
            customBorder: const StadiumBorder(),
            highlightColor: Colors.transparent,
            splashColor: scheme.onSecondaryContainer.withAlpha(26),
            hoverColor: scheme.onSurface.withAlpha(20),
            focusColor: scheme.onSurface.withAlpha(26),
            child: LayoutBuilder(
              builder: (context, constraints) => SpringValue(
                value: selected ? 1 : 0,
                spring: SpringCurve.fastEffects,
                child: icon,
                builder: (context, value, child) => _contents(
                  context,
                  constraints.maxWidth,
                  value.clamp(0.0, 1.0),
                  child!,
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _contents(
    BuildContext context,
    double width,
    double active,
    Widget icon,
  ) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final compact = widget.compact;
    final expansion = widget.expansion;
    final stacked = 1 - expansion;
    final top = (compact ? 10 : 8) * stacked;
    final indicatorHeight = 32 + 20 * expansion;
    final indicatorWidth = 56 + (width - 56) * expansion;
    final iconStart = (width - 24) / 2 * stacked + 16 * expansion;

    // Move the label past the icon before lifting it onto the same baseline.
    final across = (expansion * 2).clamp(0.0, 1.0);
    final below = (stacked * 2).clamp(0.0, 1.0);
    final highlight = Color.lerp(
      scheme.onSurface,
      scheme.onSecondaryContainer,
      expansion,
    );
    final style = TextStyle.lerp(
      theme.textTheme.labelMedium,
      theme.textTheme.labelLarge,
      expansion,
    );

    return ConstrainedBox(
      constraints: BoxConstraints(minHeight: 52 + (compact ? 22 : 18) * below),
      child: Stack(
        alignment: Alignment.center,
        clipBehavior: Clip.none,
        children: [
          Positioned(
            top: top,
            left: 0,
            right: 0,
            height: indicatorHeight,
            child: OverflowBox(
              minWidth: 0,
              maxWidth: double.infinity,
              alignment: Alignment.center,
              child: SpringValue(
                value: widget.selected ? 1 : 0,
                spring: SpringCurve.fastSpatial,
                builder: (context, open, child) => Opacity(
                  opacity: open.clamp(0.0, 1.0),
                  child: Container(
                    width: indicatorWidth * open.clamp(0.0, 1.11),
                    height: indicatorHeight,
                    decoration: ShapeDecoration(
                      color: scheme.secondaryContainer,
                      shape: const StadiumBorder(),
                    ),
                  ),
                ),
              ),
            ),
          ),
          PositionedDirectional(
            start: iconStart,
            top: top + (indicatorHeight - 24) / 2,
            child: IconTheme.merge(
              data: IconThemeData(
                color: Color.lerp(
                  scheme.onSurfaceVariant,
                  scheme.onSecondaryContainer,
                  active,
                ),
              ),
              child: icon,
            ),
          ),
          Padding(
            padding: EdgeInsetsDirectional.fromSTEB(
              4 + (iconStart + 32) * across,
              (compact ? 46 : 44) * below,
              4 + 12 * expansion,
              (compact ? 12 : 10) * below,
            ),
            child: Align(
              heightFactor: 1,
              alignment: AlignmentDirectional(-across, 0),
              child: Text(
                widget.destination.label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: style?.copyWith(
                  color: Color.lerp(scheme.onSurfaceVariant, highlight, active),
                  fontWeight: FontWeight.lerp(
                    FontWeight.w500,
                    FontWeight.w700,
                    active,
                  ),
                ),
              ),
            ),
          ),
        ],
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
      animationDuration: Duration.zero,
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
                // Keep icon targets at full size and let labels ellipsize.
                Flexible(
                  flex: actions[index].showLabel ? 1 : 0,
                  child: _ToolbarActionButton(
                    action: actions[index],
                    vibrant: vibrant,
                  ),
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
  void didUpdateWidget(_ToolbarActionButton oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.action.onPressed == null) _pressed = false;
  }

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

    final accent = widget.vibrant ? scheme.primary : scheme.secondaryContainer;
    final background = !selected
        ? accent.withAlpha(0)
        : enabled
        ? accent
        : scheme.onSurface.withAlpha(31);
    final foreground = !enabled
        ? scheme.onSurface.withAlpha(97)
        : selected
        ? (widget.vibrant ? scheme.onPrimary : scheme.onSecondaryContainer)
        : (widget.vibrant
              ? scheme.onPrimaryContainer
              : scheme.onSurfaceVariant);
    final glyph = selected ? (action.selectedIcon ?? action.icon) : action.icon;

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
            builder: (context, radius, child) => AnimatedTones(
              background: background,
              foreground: foreground,
              builder: (context, fill, ink) => Material(
                color: fill,
                animationDuration: Duration.zero,
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(radius.clamp(4.0, 24.0)),
                ),
                clipBehavior: Clip.antiAlias,
                child: IconTheme.merge(
                  data: IconThemeData(color: ink),
                  child: SpringValue(
                    value: selected ? 1 : 0,
                    spring: SpringCurve.fastEffects,
                    builder: (context, active, child) => DefaultTextStyle.merge(
                      style: theme.textTheme.labelLarge?.copyWith(
                        color: ink,
                        fontWeight: FontWeight.lerp(
                          FontWeight.w600,
                          FontWeight.w700,
                          active.clamp(0.0, 1.0),
                        ),
                      ),
                      child: child!,
                    ),
                    child: child,
                  ),
                ),
              ),
            ),
            child: InkWell(
              onTap: enabled ? activate : null,
              highlightColor: Colors.transparent,
              splashColor: foreground.withAlpha(26),
              hoverColor: foreground.withAlpha(20),
              focusColor: foreground.withAlpha(26),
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
                      FadeScaleSwitch(
                        child: Icon(glyph, size: 20, key: ValueKey(glyph)),
                      ),
                      if (action.showLabel) ...<Widget>[
                        const SizedBox(width: 6),
                        Flexible(
                          child: _ActionLabel(
                            child: Text(
                              action.label,
                              key: ValueKey(action.label),
                              overflow: TextOverflow.ellipsis,
                              maxLines: 1,
                              softWrap: false,
                            ),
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
    this.active = true,
    this.showLabel = true,
    this.rail = false,
    this.splitMenuItems,
  });

  final Widget icon;
  final String label;
  final VoidCallback? onPressed;
  final bool extended;
  final bool visible;
  final bool active;

  /// A collapsed rail puts the label below the icon. Both share the button's
  /// visibility motion and the same semantic action.
  final bool rail;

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
  bool _railLabelPressed = false;
  bool _splitPressed = false;
  bool _menuOpen = false;

  bool get _enabled =>
      widget.onPressed != null && widget.visible && widget.active;

  bool get _primaryPressed => _pressed || _railLabelPressed;

  bool get _hasSplit =>
      widget.showLabel &&
      widget.extended &&
      (widget.splitMenuItems?.isNotEmpty ?? false);

  @override
  void didUpdateWidget(ExpressiveFab oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!_enabled) _pressed = false;
    if (!_enabled || !widget.rail || widget.extended || !widget.showLabel) {
      _railLabelPressed = false;
    }
    if (!_enabled || !_hasSplit) {
      _splitPressed = false;
      _menuOpen = false;
      if (_menuController.isOpen) _menuController.close();
    }
  }

  void _handleMenuStatus(AnimationStatus status) {
    final open = status.isForwardOrCompleted;
    if (mounted && _menuOpen != open) {
      setState(() => _menuOpen = open);
    }
  }

  @override
  Widget build(BuildContext context) {
    // Scrolling the FAB away only affects its visibility. A disabled action
    // (e.g. while checking saved progress) changes both segments' colors.
    return SpringValue(
      value: widget.onPressed == null ? 0 : 1,
      spring: SpringCurve.fastEffects,
      builder: (context, amount, _) =>
          _buildButton(context, amount.clamp(0.0, 1.0)),
    );
  }

  Widget _buildButton(BuildContext context, double activity) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final disabledInk = scheme.onSurface.withAlpha(97);
    final ink = Color.lerp(disabledInk, scheme.onPrimary, activity)!;
    final fill = Color.lerp(
      scheme.onSurface.withAlpha(31),
      scheme.primary,
      activity,
    )!;
    final enabled = _enabled;
    final showLabel = widget.showLabel && widget.extended;
    final splitItems =
        widget.splitMenuItems ?? const <ExpressiveSplitMenuItem>[];
    final hasSplit = _hasSplit;
    final menuEnabled = enabled && hasSplit;
    final reduced = reduceMotion(context);

    final label = DefaultTextStyle.merge(
      style: theme.textTheme.titleMedium?.copyWith(
        color: ink,
        fontWeight: FontWeight.w700,
      ),
      child: _ActionLabel(
        useFadeTransition: true,
        child: showLabel
            ? Padding(
                key: ValueKey(widget.label),
                padding: const EdgeInsetsDirectional.only(start: 12),
                child: Text(
                  widget.label,
                  maxLines: 1,
                  softWrap: false,
                  overflow: TextOverflow.ellipsis,
                ),
              )
            : const SizedBox.shrink(),
      ),
    );

    final primarySegment = SpringValue(
      value: _primaryPressed && !reduced ? 0.94 : 1.0,
      spring: SpringCurve.fastSpatial,
      builder: (context, squish, child) =>
          Transform.scale(scale: squish, child: child),
      child: SpringValue(
        value: _primaryPressed ? 12.0 : 20.0,
        spring: SpringCurve.fastSpatial,
        builder: (context, outerRadius, child) => SpringValue(
          value: hasSplit
              ? (_primaryPressed ? 4.0 : 6.0)
              : (_primaryPressed ? 12.0 : 20.0),
          spring: SpringCurve.fastSpatial,
          builder: (context, innerRadius, child) => SpringValue(
            value: _primaryPressed ? 1.0 : 3.0,
            spring: SpringCurve.fastEffects,
            builder: (context, pressElevation, child) => Material(
              color: fill,
              animationDuration: Duration.zero,
              elevation: (activity * pressElevation).clamp(0.0, 3.0),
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
          child: child,
        ),
        child: InkWell(
          onTap: enabled ? widget.onPressed : null,
          highlightColor: Colors.transparent,
          splashColor: scheme.onPrimary.withAlpha(26),
          hoverColor: scheme.onPrimary.withAlpha(20),
          focusColor: scheme.onPrimary.withAlpha(26),
          onHighlightChanged: enabled
              ? (value) => setState(() => _pressed = value)
              : null,
          child: ConstrainedBox(
            constraints: const BoxConstraints(minWidth: 64, minHeight: 64),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 18),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  ExpressiveIndicatorColor(
                    color: ink,
                    child: IconTheme.merge(
                      data: IconThemeData(color: ink, size: 28),
                      child: SizedBox.square(
                        dimension: 28,
                        child: Center(
                          child: FadeScaleSwitch(child: widget.icon),
                        ),
                      ),
                    ),
                  ),
                  Flexible(child: label),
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
      animated: !reduced,
      onAnimationStatusChanged: _handleMenuStatus,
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
            onPressed: menuEnabled
                ? () {
                    HapticFeedback.selectionClick();
                    item.onSelected();
                  }
                : null,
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
        onTap: menuEnabled
            ? () => toggleSplitMenu(controller, isOpen: _menuOpen)
            : null,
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
              builder: (context, outerRadius, child) => SpringValue(
                value: _splitPressed ? 1.0 : 3.0,
                spring: SpringCurve.fastEffects,
                builder: (context, pressElevation, child) => Material(
                  color: fill,
                  animationDuration: Duration.zero,
                  elevation: (activity * pressElevation).clamp(0.0, 3.0),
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
              child: child,
            ),
            child: InkWell(
              onTap: menuEnabled
                  ? () => toggleSplitMenu(controller, isOpen: _menuOpen)
                  : null,
              highlightColor: Colors.transparent,
              splashColor: scheme.onPrimary.withAlpha(26),
              hoverColor: scheme.onPrimary.withAlpha(20),
              focusColor: scheme.onPrimary.withAlpha(26),
              onHighlightChanged: menuEnabled
                  ? (value) => setState(() => _splitPressed = value)
                  : null,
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
                      color: ink,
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

    final content = widget.rail
        ? Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              button,
              SpringValue(
                value: widget.extended || !widget.showLabel ? 0 : 1,
                spring: SpringCurve.defaultEffects,
                builder: (context, amount, child) {
                  if (amount <= 0) return const SizedBox.shrink();
                  final progress = amount.clamp(0.0, 1.0);
                  return ClipRect(
                    child: Align(
                      widthFactor: 1,
                      heightFactor: progress,
                      alignment: Alignment.topCenter,
                      child: FadeTransition(
                        opacity: AlwaysStoppedAnimation(progress),
                        child: child,
                      ),
                    ),
                  );
                },
                child: ExcludeSemantics(
                  child: () {
                    final railLabelInteractive =
                        enabled && !widget.extended && widget.showLabel;
                    return GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onTapDown: railLabelInteractive
                          ? (_) => setState(() => _railLabelPressed = true)
                          : null,
                      onTapUp: railLabelInteractive
                          ? (_) => setState(() => _railLabelPressed = false)
                          : null,
                      onTapCancel: railLabelInteractive
                          ? () => setState(() => _railLabelPressed = false)
                          : null,
                      onTap: railLabelInteractive ? widget.onPressed : null,
                      child: SizedBox(
                        width: 68,
                        child: Padding(
                          padding: const EdgeInsets.only(top: 6),
                          child: DefaultTextStyle.merge(
                            style: theme.textTheme.labelMedium?.copyWith(
                              color: Color.lerp(
                                disabledInk,
                                scheme.onSurface,
                                activity,
                              ),
                              fontWeight: FontWeight.w700,
                            ),
                            child: _ActionLabel(
                              useFadeTransition: true,
                              alignment: Alignment.center,
                              child: Text(
                                widget.label,
                                key: ValueKey(widget.label),
                                textAlign: TextAlign.center,
                                maxLines: 2,
                                overflow: TextOverflow.ellipsis,
                              ),
                            ),
                          ),
                        ),
                      ),
                    );
                  }(),
                ),
              ),
            ],
          )
        : button;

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
          child: content,
        ),
      ),
    );
  }
}

/// Let the outgoing text keep its full width until it has faded. Measuring
/// the new label during exit would immediately truncate a longer old label.
class _ActionLabel extends StatelessWidget {
  const _ActionLabel({
    required this.child,
    this.alignment = AlignmentDirectional.centerStart,
    this.useFadeTransition = false,
  });

  final Widget child;
  final AlignmentGeometry alignment;
  final bool useFadeTransition;

  @override
  Widget build(BuildContext context) {
    final label = FadeThroughSwap(
      alignment: alignment,
      enterOffset: Offset.zero,
      useFadeTransition: useFadeTransition,
      child: child,
    );
    if (reduceMotion(context)) return label;
    return AnimatedSize(
      duration: SpringCurve.defaultSpatial.duration,
      curve: SpringCurve.defaultSpatial,
      alignment: alignment,
      child: label,
    );
  }
}
