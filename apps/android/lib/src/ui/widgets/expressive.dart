import 'dart:math' as math;

import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../theme/app_theme.dart';
import 'common.dart';
import 'motion.dart';
import 'spring_button.dart';

/// Color of a list item or grouped card on the `surfaceContainer` page canvas.
/// Uses crisp `#FFFFFF` (`surfaceContainerLowest`) in light mode and
/// `surfaceContainerHigh` in dark mode, matching Gmail & Android 16 MD3E cards.
Color groupItemColor(ColorScheme scheme) => scheme.brightness == Brightness.dark
    ? scheme.surfaceContainerHigh
    : scheme.surfaceContainerLowest;

/// Material 3 Expressive segmented list: items stacked with small gaps, the
/// outer corners large and the inner corners small, as in Android 16 settings.
class SettingsGroup extends StatelessWidget {
  const SettingsGroup({
    super.key,
    this.title,
    required this.children,
    this.trailing,
    this.topConnected = false,
    this.bottomConnected = false,
    this.animateRows = false,
  });

  final String? title;
  final List<Widget> children;
  final Widget? trailing;
  final bool topConnected;
  final bool bottomConnected;

  /// Animate rows appended to or removed from the end of a live group.
  final bool animateRows;

  static const double outerRadius = 24;
  static const double innerRadius = 6;

  static BorderRadius radiusFor(
    int index,
    int count, {
    bool topConnected = false,
    bool bottomConnected = false,
  }) {
    const outer = Radius.circular(outerRadius);
    const inner = Radius.circular(innerRadius);
    final top = index == 0 && !topConnected ? outer : inner;
    final bottom = index == count - 1 && !bottomConnected ? outer : inner;
    return BorderRadius.vertical(top: top, bottom: bottom);
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final heading = title;
    final rows = <Widget>[];
    for (var index = 0; index < children.length; index++) {
      final radius = radiusFor(
        index,
        children.length,
        topConnected: topConnected,
        bottomConnected: bottomConnected,
      );
      // Every position keeps its spring when a former last row becomes a
      // middle row. Include the gap in the reveal so it never pops in or out.
      rows.add(
        Padding(
          padding: EdgeInsets.only(top: index == 0 ? 0 : 2),
          child: SpringValue(
            value: radius.bottomLeft.y,
            spring: SpringCurve.fastSpatial,
            builder: (context, bottom, child) => Material(
              color: groupItemColor(scheme),
              animationDuration: Duration.zero,
              shape: RoundedRectangleBorder(
                borderRadius: BorderRadius.vertical(
                  top: radius.topLeft,
                  bottom: Radius.circular(math.max(0.0, bottom)),
                ),
              ),
              clipBehavior: Clip.antiAlias,
              child: child,
            ),
            child: children[index],
          ),
        ),
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (heading != null) GroupHeader(title: heading, trailing: trailing),
        if (animateRows && !reduceMotion(context))
          _AnimatedRows(rows: rows)
        else
          ...rows,
      ],
    );
  }
}

class _AnimatedRows extends StatefulWidget {
  const _AnimatedRows({required this.rows});

  final List<Widget> rows;

  @override
  State<_AnimatedRows> createState() => _AnimatedRowsState();
}

class _AnimatedRowsState extends State<_AnimatedRows> {
  final _list = GlobalKey<AnimatedListState>();

  @override
  void didUpdateWidget(_AnimatedRows oldWidget) {
    super.didUpdateWidget(oldWidget);
    final before = oldWidget.rows.length;
    final after = widget.rows.length;
    if (after > before) {
      _list.currentState!.insertAllItems(
        before,
        after - before,
        duration: SpringCurve.defaultSpatial.duration,
      );
    }
    for (var i = before - 1; i >= after; i--) {
      final row = oldWidget.rows[i];
      // AnimatedList reverses an unfinished insertion in place. Keep the
      // same curves on that reversal so its first frame cannot jump.
      bool? fromRest;
      _list.currentState!.removeItem(i, (context, animation) {
        fromRest ??= animation.value == 1;
        return _transition(row, animation, exitCurve: fromRest!);
      }, duration: SpringCurve.defaultEffects.duration);
    }
  }

  Widget _transition(
    Widget row,
    Animation<double> animation, {
    bool exitCurve = false,
  }) {
    final exiting = animation.status == AnimationStatus.reverse;
    final size = exitCurve
        ? SpringCurve.defaultEffects.flipped
        : SpringCurve.defaultSpatial;
    final fade = exitCurve
        ? SpringCurve.fastEffects.flipped
        : SpringCurve.defaultEffects;
    return SizeTransition(
      alignment: Alignment.topCenter,
      sizeFactor: animation.drive(CurveTween(curve: size)),
      child: FadeTransition(
        opacity: animation.drive(CurveTween(curve: fade)),
        child: ExcludeSemantics(
          excluding: exiting,
          child: IgnorePointer(ignoring: exiting, child: row),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) => AnimatedList(
    key: _list,
    primary: false,
    shrinkWrap: true,
    padding: EdgeInsets.zero,
    physics: const NeverScrollableScrollPhysics(),
    initialItemCount: widget.rows.length,
    itemBuilder: (context, index, animation) =>
        _transition(widget.rows[index], animation),
  );
}

/// Section heading above a group of items.
class GroupHeader extends StatelessWidget {
  const GroupHeader({super.key, required this.title, this.trailing});

  final String title;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 4, 8, 10),
      child: Row(
        children: <Widget>[
          Expanded(
            child: Semantics(
              header: true,
              child: Text(
                title,
                style: theme.textTheme.titleSmall?.copyWith(
                  color: theme.colorScheme.primary,
                ),
              ),
            ),
          ),
          ?trailing,
        ],
      ),
    );
  }
}

/// Leading icon drawn inside a Material shape.
class ShapeIcon extends StatelessWidget {
  const ShapeIcon({
    super.key,
    required this.icon,
    this.size = 40,
    this.iconSize,
    this.shape,
    this.background,
    this.foreground,
  });

  final IconData icon;
  final double size;
  final double? iconSize;
  final RoundedPolygon? shape;
  final Color? background;
  final Color? foreground;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    // The outline and the colors settle together. Both icons inherit the
    // current foreground while the outgoing glyph is still fading.
    return AnimatedContainer(
      duration: springDuration(context, SpringCurve.fastEffects),
      curve: SpringCurve.fastEffects,
      width: size,
      height: size,
      clipBehavior: Clip.antiAlias,
      decoration: ShapeDecoration(
        shape: MaterialShapeBorder(shape: shape ?? MaterialShapes.circle),
      ),
      child: AnimatedTones(
        background: background ?? scheme.secondaryContainer,
        foreground: foreground ?? scheme.onSecondaryContainer,
        builder: (context, fill, ink) => ColoredBox(
          color: fill,
          child: Center(
            child: IconTheme.merge(
              data: IconThemeData(color: ink, size: iconSize ?? size * 0.5),
              child: FadeScaleSwitch(child: Icon(icon, key: ValueKey(icon))),
            ),
          ),
        ),
      ),
    );
  }
}

/// One row of a [SettingsGroup]: icon, title, supporting text and an optional
/// trailing control. [below] holds wide controls such as button groups,
/// sliders or text fields under the text.
class SettingTile extends StatelessWidget {
  const SettingTile({
    super.key,
    required this.title,
    this.subtitle,
    this.subtitleKey,
    this.icon,
    this.trailing,
    this.below,
    this.dimTrailing = true,
    this.dimBelow = true,
    this.onTap,
    this.enabled = true,
    this.selected = false,
    this.destructive = false,
    this.highlightPulse = 0,
    this.highlightDelay = Duration.zero,
    this.subtitleColor,
    this.semanticsLabel,
  });

  final String title;
  final String? subtitle;

  /// Use a stable identity for live values that update while typing.
  final Object? subtitleKey;
  final IconData? icon;
  final Widget? trailing;
  final Widget? below;

  /// Controls with their own disabled colors opt out of the row's dimming.
  final bool dimTrailing;
  final bool dimBelow;
  final VoidCallback? onTap;
  final bool enabled;
  final bool selected;
  final bool destructive;
  final int highlightPulse;
  final Duration highlightDelay;
  final Color? subtitleColor;
  final String? semanticsLabel;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final leading = icon;
    final note = subtitle;
    Widget dimmed(Widget child) => AnimatedOpacity(
      duration: springDuration(context, SpringCurve.fastEffects),
      curve: SpringCurve.fastEffects,
      opacity: enabled ? 1 : 0.38,
      child: child,
    );

    final text = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(
          title,
          style: theme.textTheme.bodyLarge?.copyWith(
            fontWeight: selected ? FontWeight.w700 : FontWeight.w500,
            color: destructive
                ? scheme.error
                : selected
                ? scheme.primary
                : scheme.onSurface,
          ),
        ),
        FadeThroughSwap(
          animateSize: true,
          alignment: AlignmentDirectional.topStart,
          enterOffset: const Offset(0, 4),
          child: note == null || note.isEmpty
              ? const SizedBox.shrink()
              : Padding(
                  key: ValueKey(subtitleKey ?? note),
                  padding: const EdgeInsets.only(top: 2),
                  child: Text(
                    note,
                    style: theme.textTheme.bodyMedium?.copyWith(
                      color: subtitleColor ?? scheme.onSurfaceVariant,
                    ),
                  ),
                ),
        ),
      ],
    );
    final content = Padding(
      padding: const EdgeInsets.fromLTRB(16, 14, 16, 14),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              if (leading != null) ...[
                dimmed(
                  SpringBounce(
                    trigger: highlightPulse,
                    from: highlightPulse > 0 ? 0.82 : 1.0,
                    delay: highlightDelay,
                    animateOnMount: highlightPulse > 0,
                    child: ShapeIcon(
                      icon: leading,
                      background: destructive ? scheme.errorContainer : null,
                      foreground: destructive ? scheme.onErrorContainer : null,
                    ),
                  ),
                ),
                const SizedBox(width: 16),
              ],
              Expanded(child: dimmed(text)),
              if (trailing != null) ...[
                const SizedBox(width: 12),
                dimTrailing ? dimmed(trailing!) : trailing!,
              ],
            ],
          ),
          if (below != null)
            Padding(
              padding: EdgeInsetsDirectional.only(
                top: 14,
                start: leading == null ? 0 : 56,
              ),
              child: dimBelow ? dimmed(below!) : below,
            ),
        ],
      ),
    );
    final tappable = onTap != null && enabled;
    final stateTint = destructive ? scheme.error : scheme.onSurface;
    return Semantics(
      label: semanticsLabel,
      button: tappable,
      enabled: enabled,
      child: InkWell(
        onTap: tappable ? onTap : null,
        highlightColor: Colors.transparent,
        splashColor: stateTint.withAlpha(26),
        hoverColor: stateTint.withAlpha(20),
        focusColor: stateTint.withAlpha(26),
        child: HighlightPulse(
          pulse: highlightPulse,
          delay: highlightDelay,
          color: destructive ? scheme.error : scheme.primary,
          child: IgnorePointer(ignoring: !enabled, child: content),
        ),
      ),
    );
  }
}

/// Switch row; the whole tile toggles the value.
class SwitchTile extends StatelessWidget {
  const SwitchTile({
    super.key,
    required this.title,
    required this.value,
    required this.onChanged,
    this.subtitle,
    this.icon,
    this.enabled = true,
    this.switchKey,
    this.highlightPulse = 0,
    this.highlightDelay = Duration.zero,
  });

  final String title;
  final String? subtitle;
  final IconData? icon;
  final bool value;
  final ValueChanged<bool> onChanged;
  final bool enabled;
  final Key? switchKey;
  final int highlightPulse;
  final Duration highlightDelay;

  void _toggle(bool next) {
    HapticFeedback.selectionClick();
    onChanged(next);
  }

  @override
  Widget build(BuildContext context) {
    return MergeSemantics(
      child: SettingTile(
        title: title,
        subtitle: subtitle,
        icon: icon,
        enabled: enabled,
        highlightPulse: highlightPulse,
        highlightDelay: highlightDelay,
        onTap: enabled ? () => _toggle(!value) : null,
        dimTrailing: false,
        trailing: Switch(
          key: switchKey,
          value: value,
          onChanged: enabled ? _toggle : null,
        ),
      ),
    );
  }
}

/// Folder or file selection row. An empty value shows a prominent "Choose"
/// button; a chosen path is shown in full with a change action.
class PathTile extends StatelessWidget {
  const PathTile({
    super.key,
    required this.title,
    required this.value,
    required this.onBrowse,
    required this.chooseLabel,
    required this.emptyLabel,
    required this.browseTooltip,
    this.icon = Icons.folder_outlined,
    this.onClear,
    this.clearTooltip,
    this.enabled = true,
    this.required = false,
    this.highlightPulse = 0,
    this.highlightDelay = Duration.zero,
  });

  final String title;
  final String value;
  final VoidCallback onBrowse;
  final String chooseLabel;
  final String emptyLabel;
  final String browseTooltip;
  final IconData icon;
  final VoidCallback? onClear;
  final String? clearTooltip;
  final bool enabled;

  /// Highlights an empty value as something to fix before building.
  final bool required;
  final int highlightPulse;
  final Duration highlightDelay;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final empty = value.trim().isEmpty;
    final Widget trailing;
    if (empty) {
      trailing = SpringButton(
        key: const ValueKey('choose'),
        builder: (states) => FilledButton.tonal(
          statesController: states,
          style: const ButtonStyle(
            padding: WidgetStatePropertyAll<EdgeInsetsGeometry>(
              EdgeInsets.symmetric(horizontal: 14),
            ),
          ),
          onPressed: enabled ? onBrowse : null,
          child: FittedBox(
            fit: BoxFit.scaleDown,
            child: Text(chooseLabel, maxLines: 1),
          ),
        ),
      );
    } else if (onClear != null) {
      trailing = SpringButton.icon(
        key: const ValueKey('clear'),
        builder: (states) => IconButton(
          statesController: states,
          tooltip: clearTooltip,
          onPressed: enabled ? onClear : null,
          icon: const Icon(Icons.close_rounded),
        ),
      );
    } else {
      trailing = SpringButton.icon(
        key: const ValueKey('edit'),
        builder: (states) => IconButton(
          statesController: states,
          tooltip: browseTooltip,
          onPressed: enabled ? onBrowse : null,
          icon: const Icon(Icons.edit_outlined),
        ),
      );
    }
    final slotWidth = (44 + 4 * MediaQuery.textScalerOf(context).scale(15))
        .clamp(104.0, 128.0);
    return SettingTile(
      title: title,
      subtitle: empty ? emptyLabel : value,
      subtitleColor: empty && required ? scheme.error : null,
      icon: icon,
      enabled: enabled,
      highlightPulse: highlightPulse,
      highlightDelay: highlightDelay,
      onTap: onBrowse,
      dimTrailing: false,
      // Reserve the label slot while swapping controls. Otherwise a long
      // path rewraps on every frame as the action changes width.
      trailing: ConstrainedBox(
        constraints: BoxConstraints(
          minWidth: slotWidth,
          maxWidth: slotWidth,
          minHeight: 48,
        ),
        child: Align(
          alignment: AlignmentDirectional.centerEnd,
          widthFactor: 1,
          heightFactor: 1,
          child: FadeThroughSwap(
            alignment: AlignmentDirectional.centerEnd,
            enterOffset: Offset.zero,
            enterScale: 0.90,
            exitScale: 0.90,
            child: trailing,
          ),
        ),
      ),
    );
  }
}

/// Material 3 Expressive connected button group with single selection.
///
/// Motion follows the Expressive spec: the pressed button widens while its
/// neighbors give way, and the selected button's inner corners morph to a
/// full pill, both on fast spatial springs. Options that do not fit on one
/// row fall back to an even grid of standalone pills.
class ConnectedButtonGroup<T> extends StatefulWidget {
  const ConnectedButtonGroup({
    super.key,
    required this.values,
    required this.labels,
    required this.selected,
    required this.onSelected,
    this.icons,
    this.minSegmentWidth = 72,
  }) : assert(values.length == labels.length),
       assert(icons == null || icons.length == values.length);

  final List<T> values;
  final List<String> labels;
  final T? selected;

  /// Null disables the group.
  final ValueChanged<T>? onSelected;
  final List<IconData?>? icons;
  final double minSegmentWidth;

  @override
  State<ConnectedButtonGroup<T>> createState() =>
      _ConnectedButtonGroupState<T>();
}

class _SegmentEntry<T> {
  _SegmentEntry({
    required this.value,
    required this.label,
    required this.icon,
    required this.controller,
  }) : presence = CurvedAnimation(
         parent: controller,
         curve: SpringCurve.fastSpatial,
         reverseCurve: SpringCurve.fastEffects.flipped,
       ),
       opacity = CurvedAnimation(
         parent: controller,
         curve: SpringCurve.fastEffects,
         reverseCurve: SpringCurve.fastEffects.flipped,
       );

  final T value;
  String label;
  IconData? icon;
  final AnimationController controller;
  final CurvedAnimation presence;
  final CurvedAnimation opacity;
  bool exiting = false;
  bool disposed = false;

  void dispose() {
    if (disposed) {
      return;
    }
    disposed = true;
    presence.dispose();
    opacity.dispose();
    controller.dispose();
  }
}

class _ConnectedButtonGroupState<T> extends State<ConnectedButtonGroup<T>>
    with TickerProviderStateMixin {
  final List<_SegmentEntry<T>> _entries = <_SegmentEntry<T>>[];
  final List<_SegmentEntry<T>> _disposing = <_SegmentEntry<T>>[];
  T? _pressedValue;
  T? _lastPressedValue;
  bool _reducedMotion = false;
  bool _disposeScheduled = false;

  /// Share of the row the pressed button grows by.
  static const double _pressGrowth = 0.15;

  @override
  void initState() {
    super.initState();
    for (var i = 0; i < widget.values.length; i++) {
      _entries.add(
        _createEntry(
          widget.values[i],
          widget.labels[i],
          widget.icons?[i],
          initialValue: 1.0,
        ),
      );
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _reducedMotion = reduceMotion(context);
    if (_reducedMotion) {
      // Dismissing an outgoing segment removes it through its status listener.
      for (final entry in _entries.toList()) {
        if (entry.controller.isAnimating) {
          entry.controller.value = entry.exiting ? 0 : 1;
        }
      }
    }
  }

  _SegmentEntry<T> _createEntry(
    T value,
    String label,
    IconData? icon, {
    required double initialValue,
  }) {
    final controller = AnimationController(
      vsync: this,
      duration: _reducedMotion
          ? Duration.zero
          : SpringCurve.fastSpatial.duration,
      reverseDuration: _reducedMotion
          ? Duration.zero
          : SpringCurve.fastEffects.duration,
      value: initialValue,
    );
    final entry = _SegmentEntry<T>(
      value: value,
      label: label,
      icon: icon,
      controller: controller,
    );
    controller.addStatusListener((status) {
      if (status == AnimationStatus.dismissed && entry.exiting && mounted) {
        setState(() {
          _entries.remove(entry);
        });
        _scheduleDispose(entry);
      }
    });
    return entry;
  }

  void _startExit(_SegmentEntry<T> entry) {
    if (entry.exiting) {
      return;
    }
    entry.exiting = true;
    entry.controller.reverseDuration = _reducedMotion
        ? Duration.zero
        : SpringCurve.fastEffects.duration;
    entry.controller.reverse();
  }

  void _scheduleDispose(_SegmentEntry<T> entry) {
    _disposing.add(entry);
    if (_disposeScheduled) {
      return;
    }
    _disposeScheduled = true;
    SchedulerBinding.instance.addPostFrameCallback((_) {
      _disposeScheduled = false;
      for (final item in _disposing) {
        item.dispose();
      }
      _disposing.clear();
    });
  }

  @override
  void didUpdateWidget(covariant ConnectedButtonGroup<T> oldWidget) {
    super.didUpdateWidget(oldWidget);
    final nextSet = widget.values.toSet();
    if (widget.onSelected == null || !nextSet.contains(_pressedValue)) {
      _pressedValue = null;
    }
    if (_lastPressedValue != null && !nextSet.contains(_lastPressedValue)) {
      _lastPressedValue = null;
    }

    final oldByValue = <T, _SegmentEntry<T>>{
      for (final entry in _entries) entry.value: entry,
    };
    final afterRemoved = <T?, List<_SegmentEntry<T>>>{};
    T? anchor;
    for (final entry in _entries) {
      if (nextSet.contains(entry.value)) {
        anchor = entry.value;
      } else if (!_reducedMotion && entry.controller.value > 0) {
        afterRemoved.putIfAbsent(anchor, () => <_SegmentEntry<T>>[]).add(entry);
      } else {
        _scheduleDispose(entry);
      }
    }

    final updated = <_SegmentEntry<T>>[];
    for (final leading in afterRemoved[null] ?? <_SegmentEntry<T>>[]) {
      _startExit(leading);
      updated.add(leading);
    }

    for (var i = 0; i < widget.values.length; i++) {
      final value = widget.values[i];
      final label = widget.labels[i];
      final icon = widget.icons?[i];
      final existing = oldByValue[value];
      final _SegmentEntry<T> entry;
      if (existing != null) {
        existing.label = label;
        existing.icon = icon;
        existing.exiting = false;
        existing.controller.duration = _reducedMotion
            ? Duration.zero
            : SpringCurve.fastSpatial.duration;
        if (existing.controller.status != AnimationStatus.forward &&
            !existing.controller.isCompleted) {
          existing.controller.forward();
        }
        entry = existing;
      } else {
        entry = _createEntry(
          value,
          label,
          icon,
          initialValue: _reducedMotion ? 1.0 : 0.0,
        );
        if (!_reducedMotion) {
          entry.controller.forward();
        }
      }
      updated.add(entry);
      final trailing = afterRemoved[value];
      if (trailing != null) {
        for (final removed in trailing) {
          _startExit(removed);
          updated.add(removed);
        }
      }
    }

    _entries
      ..clear()
      ..addAll(updated);
  }

  @override
  void dispose() {
    for (final entry in _entries) {
      entry.dispose();
    }
    for (final entry in _disposing) {
      entry.dispose();
    }
    _entries.clear();
    _disposing.clear();
    super.dispose();
  }

  void _select(T value) {
    final callback = widget.onSelected;
    if (callback == null || value == widget.selected) {
      return;
    }
    HapticFeedback.selectionClick();
    callback(value);
  }

  Widget _segment(_SegmentEntry<T> entry, _SegmentPosition position) {
    final value = entry.value;
    final interactive = widget.onSelected != null && !entry.exiting;
    return _Segment(
      key: ValueKey<T>(value),
      label: entry.label,
      icon: entry.icon,
      selected: value == widget.selected,
      position: position,
      pressed: _pressedValue == value && !entry.exiting,
      onPressedChanged: !interactive
          ? null
          : (pressed) => setState(() {
              if (pressed) {
                _pressedValue = value;
                _lastPressedValue = value;
              } else if (_pressedValue == value) {
                _pressedValue = null;
              }
            }),
      onPressed: !interactive ? null : () => _select(value),
    );
  }

  _SegmentPosition _positionFor(int index, int count) {
    if (count <= 1) {
      return _SegmentPosition.alone;
    }
    if (index == 0) {
      return _SegmentPosition.first;
    }
    if (index == count - 1) {
      return _SegmentPosition.last;
    }
    return _SegmentPosition.middle;
  }

  @override
  Widget build(BuildContext context) {
    final activeEntries = _entries
        .where((entry) => !entry.exiting)
        .toList(growable: false);
    final activeCount = activeEntries.length;
    final textScale = (MediaQuery.textScalerOf(context).scale(14) / 14).clamp(
      1.0,
      2.0,
    );
    final minWidth = widget.minSegmentWidth * textScale;
    return LayoutBuilder(
      builder: (context, constraints) {
        if (!constraints.hasBoundedWidth) {
          return SizedBox(
            height: _SegmentState.height,
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                for (var i = 0; i < activeCount; i++) ...<Widget>[
                  if (i > 0) const SizedBox(width: 2),
                  _segment(activeEntries[i], _positionFor(i, activeCount)),
                ],
              ],
            ),
          );
        }

        final width = constraints.maxWidth;
        bool fits(int count) =>
            width >= count * minWidth + math.max(0, count - 1) * 2;

        // A grid reflows whole rows. Fade between the two layouts and animate
        // their height instead of squeezing a departing grid item into the row.
        final entries = fits(_entries.length) ? _entries : activeEntries;
        final useGrid = !fits(activeCount);
        return AnimatedBuilder(
          animation: Listenable.merge(<Listenable>[
            if (!useGrid)
              for (final entry in entries) entry.controller,
          ]),
          builder: (context, _) => SpringValue(
            value: _pressedValue == null || _reducedMotion ? 0.0 : 1.0,
            spring: SpringCurve.fastSpatial,
            builder: (context, press, _) => FadeThroughSwap(
              animateSize: true,
              enterOffset: Offset.zero,
              child: useGrid
                  ? _buildGrid(activeEntries, width, minWidth, press)
                  : _buildRow(entries, activeCount, width, press),
            ),
          ),
        );
      },
    );
  }

  Widget _buildGrid(
    List<_SegmentEntry<T>> entries,
    double width,
    double minWidth,
    double press,
  ) {
    final perRow = math.max(1, ((width + 2) / (minWidth + 2)).floor());
    return Column(
      key: ValueKey((perRow, entries.length)),
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        for (
          var start = 0;
          start < entries.length;
          start += perRow
        ) ...<Widget>[
          if (start > 0) const SizedBox(height: 8),
          _buildGridRow(
            entries.sublist(start, math.min(start + perRow, entries.length)),
            perRow,
            press,
          ),
        ],
      ],
    );
  }

  Widget _buildGridRow(
    List<_SegmentEntry<T>> rowEntries,
    int perRow,
    double press,
  ) {
    final rowCount = rowEntries.length;
    final rowHasPressed =
        _lastPressedValue != null &&
        rowCount > 1 &&
        rowEntries.any((entry) => entry.value == _lastPressedValue);
    return SizedBox(
      height: _SegmentState.height,
      child: Row(
        children: <Widget>[
          for (var column = 0; column < perRow; column++) ...<Widget>[
            if (column > 0) const SizedBox(width: 2),
            if (column < rowCount)
              Expanded(
                flex: math.max(1, () {
                  final double pressWeight;
                  if (!rowHasPressed) {
                    pressWeight = 1.0;
                  } else if (rowEntries[column].value == _lastPressedValue) {
                    pressWeight = 1.0 + _pressGrowth * (rowCount - 1) * press;
                  } else {
                    pressWeight = 1.0 - _pressGrowth * press;
                  }
                  return (pressWeight * 10000).round();
                }()),
                child: _segment(
                  rowEntries[column],
                  _positionFor(column, rowCount),
                ),
              )
            else
              const Expanded(flex: 10000, child: SizedBox.shrink()),
          ],
        ],
      ),
    );
  }

  Widget _buildRow(
    List<_SegmentEntry<T>> entries,
    int activeCount,
    double width,
    double press,
  ) {
    final count = entries.length;
    if (count == 0) {
      return const SizedBox(height: _SegmentState.height);
    }
    final presences = <double>[
      for (final entry in entries) entry.presence.value.clamp(0.0, 1.3),
    ];
    final gaps = <double>[
      for (var i = 0; i < count; i++)
        i == 0
            ? 0.0
            : 2.0 * math.min(presences[i - 1], presences[i]).clamp(0.0, 1.0),
    ];
    var totalGap = 0.0;
    for (final gap in gaps) {
      totalGap += gap;
    }
    final availableWidth = math.max(0.0, width - totalGap);
    // Relative widths let the fading row obey the new constraints even if a
    // window resize makes it considerably narrower in a single frame.
    final flexes = <int>[];
    for (var i = 0; i < count; i++) {
      final entry = entries[i];
      final double pressWeight;
      if (entry.exiting || _lastPressedValue == null || activeCount <= 1) {
        pressWeight = 1.0;
      } else if (entry.value == _lastPressedValue) {
        pressWeight = 1.0 + _pressGrowth * (activeCount - 1) * press;
      } else {
        pressWeight = 1.0 - _pressGrowth * press;
      }
      flexes.add(math.max(1, (presences[i] * pressWeight * 10000).round()));
    }

    return SizedBox(
      height: _SegmentState.height,
      child: Row(
        children: <Widget>[
          for (var i = 0; i < count; i++) ...<Widget>[
            if (gaps[i] > 0) SizedBox(width: gaps[i]),
            Expanded(
              flex: flexes[i],
              child: _buildSegmentCell(
                entries[i],
                _positionFor(i, count),
                availableWidth,
                activeCount,
              ),
            ),
          ],
        ],
      ),
    );
  }

  Widget _buildSegmentCell(
    _SegmentEntry<T> entry,
    _SegmentPosition position,
    double availableWidth,
    int activeCount,
  ) {
    final segment = _segment(entry, position);
    final animatingPresence =
        entry.exiting ||
        entry.controller.isAnimating ||
        entry.presence.value < 0.999;
    if (!animatingPresence) {
      return segment;
    }
    final naturalDenominator = math.max(
      1,
      activeCount + (entry.exiting ? 1 : 0),
    );
    final naturalWidth = math.max(
      widget.minSegmentWidth,
      availableWidth / naturalDenominator,
    );
    return ClipRect(
      child: Opacity(
        opacity: entry.opacity.value.clamp(0.0, 1.0),
        child: OverflowBox(
          alignment: Alignment.center,
          minWidth: naturalWidth,
          maxWidth: naturalWidth,
          minHeight: _SegmentState.height,
          maxHeight: _SegmentState.height,
          child: IgnorePointer(ignoring: entry.exiting, child: segment),
        ),
      ),
    );
  }
}

enum _SegmentPosition { first, middle, last, alone }

class _Segment extends StatefulWidget {
  const _Segment({
    super.key,
    required this.label,
    required this.icon,
    required this.selected,
    required this.position,
    required this.pressed,
    required this.onPressed,
    required this.onPressedChanged,
  });

  final String label;
  final IconData? icon;
  final bool selected;
  final _SegmentPosition position;
  final bool pressed;
  final VoidCallback? onPressed;
  final ValueChanged<bool>? onPressedChanged;

  @override
  State<_Segment> createState() => _SegmentState();
}

class _SegmentState extends State<_Segment> {
  static const double height = 48;
  static const double _full = height / 2;

  /// Inner corner radius: distinct rounded rectangle for standalone pills,
  /// small divider corner for connected pills, tighter while pressed, and a
  /// full pill once selected.
  double get _innerTarget {
    if (widget.selected) {
      return widget.pressed ? 16 : _full;
    }
    if (widget.position == _SegmentPosition.alone) {
      return widget.pressed ? 8 : 12;
    }
    return widget.pressed ? 4 : 8;
  }

  BorderRadius _radius(double inner) {
    const full = Radius.circular(_full);
    final corner = Radius.circular(inner.clamp(0.0, _full));
    return switch (widget.position) {
      _SegmentPosition.first => BorderRadius.horizontal(
        left: full,
        right: corner,
      ),
      _SegmentPosition.last => BorderRadius.horizontal(
        left: corner,
        right: full,
      ),
      _SegmentPosition.middle ||
      _SegmentPosition.alone => BorderRadius.all(corner),
    };
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final enabled = widget.onPressed != null;
    final selected = widget.selected;
    final unselectedFill = scheme.brightness == Brightness.dark
        ? scheme.surfaceContainerHighest
        : scheme.surfaceContainer;
    // M3E filled toggle button colors (Compose ToggleButton defaults):
    // checked primary / onPrimary, unchecked surfaceContainer.
    var background = selected ? scheme.primary : unselectedFill;
    var foreground = selected ? scheme.onPrimary : scheme.onSurfaceVariant;
    if (!enabled) {
      background = selected
          ? scheme.onSurface.withAlpha(31)
          : scheme.onSurface.withAlpha(15);
      foreground = scheme.onSurface.withAlpha(97);
    }
    return Semantics(
      container: true,
      button: true,
      selected: selected,
      enabled: enabled,
      inMutuallyExclusiveGroup: true,
      label: widget.label,
      onTap: widget.onPressed,
      excludeSemantics: true,
      child: SpringValue(
        value:
            widget.position == _SegmentPosition.alone &&
                widget.pressed &&
                !reduceMotion(context)
            ? 0.96
            : 1.0,
        spring: SpringCurve.fastSpatial,
        builder: (context, squish, child) => Transform.scale(
          scale: squish,
          transformHitTests: false,
          child: child,
        ),
        child: AnimatedTones(
          background: background,
          foreground: foreground,
          builder: (context, fill, ink) => SpringValue(
            value: _innerTarget,
            spring: SpringCurve.fastSpatial,
            builder: (context, inner, child) => Material(
              color: fill,
              animationDuration: Duration.zero,
              shape: RoundedRectangleBorder(borderRadius: _radius(inner)),
              clipBehavior: Clip.antiAlias,
              child: child,
            ),
            child: InkWell(
              onTap: widget.onPressed,
              highlightColor: Colors.transparent,
              splashColor: foreground.withAlpha(26),
              hoverColor: foreground.withAlpha(20),
              focusColor: foreground.withAlpha(26),
              onHighlightChanged: widget.onPressedChanged,
              child: SizedBox(
                height: height,
                child: LayoutBuilder(
                  builder: (context, constraints) =>
                      _label(context, constraints.maxWidth, theme, ink),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _label(
    BuildContext context,
    double width,
    ThemeData theme,
    Color ink,
  ) {
    final glyph = widget.selected && width >= 112
        ? Icons.check_rounded
        : width >= 96
        ? widget.icon
        : null;
    final leading = glyph == null
        ? const SizedBox.shrink()
        : Padding(
            key: ValueKey(glyph),
            padding: const EdgeInsetsDirectional.only(end: 6),
            child: Icon(glyph, size: 18),
          );
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 10),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.center,
        children: [
          IconTheme.merge(
            data: IconThemeData(color: ink),
            // AnimatedSwitcher retains the old glyph until its fade ends.
            // Reserve space from the target so the label moves immediately.
            child: SpringValue(
              value: glyph == null ? 0 : 1,
              spring: SpringCurve.fastSpatial,
              builder: (context, amount, child) => Align(
                alignment: AlignmentDirectional.centerEnd,
                widthFactor: math.max(0, amount),
                heightFactor: 1,
                child: child,
              ),
              child: SizedBox(
                width: 24,
                child: FadeScaleSwitch(child: leading),
              ),
            ),
          ),
          Flexible(
            child: AnimatedDefaultTextStyle(
              duration: springDuration(context, SpringCurve.fastEffects),
              curve: SpringCurve.fastEffects,
              style: (theme.textTheme.labelLarge ?? const TextStyle()).copyWith(
                fontWeight: widget.selected ? FontWeight.w700 : FontWeight.w500,
              ),
              child: Text(
                widget.label,
                style: TextStyle(color: ink),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// Large selectable option with an icon whose shape morphs when selected.
class ChoiceCard extends StatefulWidget {
  const ChoiceCard({
    super.key,
    required this.title,
    required this.description,
    required this.icon,
    required this.selected,
    required this.onSelected,
    this.selectedShape,
    this.highlightPulse = 0,
    this.highlightDelay = Duration.zero,
  });

  final String title;
  final String description;
  final IconData icon;
  final bool selected;
  final VoidCallback? onSelected;
  final RoundedPolygon? selectedShape;
  final int highlightPulse;
  final Duration highlightDelay;

  @override
  State<ChoiceCard> createState() => _ChoiceCardState();
}

class _ChoiceCardState extends State<ChoiceCard> {
  bool _pressed = false;
  int _bounceToken = 0;
  Duration _bounceDelay = Duration.zero;

  @override
  void initState() {
    super.initState();
    if (widget.highlightPulse > 0) {
      _bounceToken = 1;
      _bounceDelay = widget.highlightDelay;
    }
  }

  @override
  void didUpdateWidget(ChoiceCard oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.selected || widget.onSelected == null) _pressed = false;
    if (widget.selected != oldWidget.selected) {
      _bounceToken++;
      _bounceDelay = Duration.zero;
    } else if (widget.highlightPulse != oldWidget.highlightPulse &&
        widget.highlightPulse > 0) {
      _bounceToken++;
      _bounceDelay = widget.highlightDelay;
    }
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final selected = widget.selected;
    final enabled = widget.onSelected != null;
    final interactive = enabled && !selected;
    final badge = SpringBounce(
      trigger: _bounceToken,
      delay: _bounceDelay,
      animateOnMount: widget.highlightPulse > 0,
      child: ShapeIcon(
        icon: widget.icon,
        size: 48,
        shape: selected
            ? (widget.selectedShape ?? MaterialShapes.cookie9Sided)
            : MaterialShapes.circle,
        background: selected ? scheme.primary : scheme.surfaceContainerHighest,
        foreground: selected ? scheme.onPrimary : scheme.onSurfaceVariant,
      ),
    );
    final indicator = FadeScaleSwitch(
      child: Icon(
        selected
            ? Icons.check_circle_rounded
            : Icons.radio_button_unchecked_rounded,
        key: ValueKey(selected),
        color: selected ? scheme.primary : scheme.outline,
      ),
    );
    return Semantics(
      inMutuallyExclusiveGroup: true,
      checked: selected,
      enabled: enabled,
      child: SpringValue(
        value: _pressed && !reduceMotion(context) ? 0.97 : 1.0,
        spring: SpringCurve.fastSpatial,
        builder: (context, scale, child) =>
            Transform.scale(scale: scale, child: child),
        child: SpringValue(
          value: selected ? 1 : 0,
          spring: SpringCurve.fastEffects,
          builder: (context, amount, _) {
            final t = amount.clamp(0.0, 1.0);
            // Selection uses the secondary container role, like navigation
            // indicators and selected chips; tertiary stays for accents.
            final fill = Color.lerp(
              groupItemColor(scheme),
              scheme.secondaryContainer,
              t,
            )!;
            final stateTint = selected
                ? scheme.onSecondaryContainer
                : scheme.onSurface;
            final labels = Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  widget.title,
                  style: theme.textTheme.titleMedium?.copyWith(
                    color: Color.lerp(
                      scheme.onSurface,
                      scheme.onSecondaryContainer,
                      t,
                    ),
                  ),
                ),
                const SizedBox(height: 2),
                Text(
                  widget.description,
                  style: theme.textTheme.bodyMedium?.copyWith(
                    color: Color.lerp(
                      scheme.onSurfaceVariant,
                      scheme.onSecondaryContainer,
                      t,
                    ),
                  ),
                ),
              ],
            );
            final body = Padding(
              padding: const EdgeInsets.all(16),
              child: Row(
                children: [
                  badge,
                  const SizedBox(width: 16),
                  Expanded(child: labels),
                  const SizedBox(width: 8),
                  indicator,
                ],
              ),
            );
            return SpringValue(
              value: _pressed ? 12 : (selected ? 28 : 18),
              spring: SpringCurve.fastSpatial,
              builder: (context, radius, child) => Material(
                color: fill,
                animationDuration: Duration.zero,
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(math.max(0, radius)),
                ),
                clipBehavior: Clip.antiAlias,
                child: child,
              ),
              child: InkWell(
                onTap: interactive
                    ? () {
                        HapticFeedback.selectionClick();
                        widget.onSelected!();
                      }
                    : null,
                highlightColor: Colors.transparent,
                splashColor: stateTint.withAlpha(26),
                hoverColor: stateTint.withAlpha(20),
                focusColor: stateTint.withAlpha(26),
                onHighlightChanged: interactive
                    ? (pressed) => setState(() => _pressed = pressed)
                    : null,
                child: HighlightPulse(
                  pulse: widget.highlightPulse,
                  delay: widget.highlightDelay,
                  color: scheme.primary,
                  child: AnimatedOpacity(
                    duration: springDuration(context, SpringCurve.fastEffects),
                    curve: SpringCurve.fastEffects,
                    opacity: enabled ? 1 : 0.5,
                    child: body,
                  ),
                ),
              ),
            );
          },
        ),
      ),
    );
  }
}

enum NoteTone { info, warning, error, success }

/// Tonal callout for hints and problems.
class NoteCard extends StatelessWidget {
  const NoteCard({
    super.key,
    required this.text,
    this.icon,
    this.tone = NoteTone.info,
    this.action,
    this.animateText = false,
  });

  final String text;
  final IconData? icon;
  final NoteTone tone;
  final Widget? action;
  final bool animateText;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final (background, foreground, defaultIcon) = switch (tone) {
      NoteTone.info => (
        scheme.secondaryContainer,
        scheme.onSecondaryContainer,
        Icons.info_outline_rounded,
      ),
      NoteTone.warning => (
        scheme.tertiaryContainer,
        scheme.onTertiaryContainer,
        Icons.warning_amber_rounded,
      ),
      NoteTone.error => (
        scheme.errorContainer,
        scheme.onErrorContainer,
        Icons.error_outline_rounded,
      ),
      NoteTone.success => (
        scheme.primaryContainer,
        scheme.onPrimaryContainer,
        Icons.check_circle_outline_rounded,
      ),
    };
    final glyph = icon ?? defaultIcon;
    final message = animateText
        ? FadeThroughSwap(
            animateSize: true,
            alignment: AlignmentDirectional.topStart,
            child: SizedBox(
              key: ValueKey(text),
              width: double.infinity,
              child: Text(text),
            ),
          )
        : Text(text);
    return AnimatedTones(
      background: background,
      foreground: foreground,
      spring: SpringCurve.defaultEffects,
      builder: (context, fill, ink) => Container(
        padding: const EdgeInsets.fromLTRB(16, 14, 16, 14),
        decoration: BoxDecoration(
          color: fill,
          borderRadius: BorderRadius.circular(20),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                IconTheme.merge(
                  data: IconThemeData(color: ink, size: 20),
                  child: FadeScaleSwitch(
                    child: Icon(glyph, key: ValueKey(glyph)),
                  ),
                ),
                const SizedBox(width: 12),
                Expanded(
                  child: DefaultTextStyle(
                    style: (theme.textTheme.bodyMedium ?? const TextStyle())
                        .copyWith(color: ink),
                    child: message,
                  ),
                ),
              ],
            ),
            if (action != null)
              Padding(
                padding: const EdgeInsetsDirectional.only(start: 32, top: 8),
                child: action,
              ),
          ],
        ),
      ),
    );
  }
}

/// Integer field with decrease/increase buttons.
class NumberStepper extends StatelessWidget {
  const NumberStepper({
    super.key,
    required this.value,
    required this.onChanged,
    required this.decreaseTooltip,
    required this.increaseTooltip,
    this.min = 0,
    this.max = 9999,
    this.label,
    this.enabled = true,
  });

  final String value;
  final ValueChanged<String> onChanged;
  final String decreaseTooltip;
  final String increaseTooltip;
  final int min;
  final int max;
  final String? label;
  final bool enabled;

  void _step(int delta) {
    final current = int.tryParse(value.trim()) ?? min;
    final next = (current + delta).clamp(min, max);
    if (next != current) {
      HapticFeedback.selectionClick();
    }
    onChanged(next.toString());
  }

  @override
  Widget build(BuildContext context) {
    final current = int.tryParse(value.trim());
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        SpringButton.icon(
          builder: (states) => IconButton.filledTonal(
            statesController: states,
            tooltip: decreaseTooltip,
            onPressed: enabled && (current == null || current > min)
                ? () => _step(-1)
                : null,
            icon: const Icon(Icons.remove_rounded),
          ),
        ),
        const SizedBox(width: 6),
        SizedBox(
          width: 72,
          child: SettingTextField(
            label: label,
            value: value,
            enabled: enabled,
            textAlign: TextAlign.center,
            dense: true,
            keyboardType: TextInputType.number,
            inputFormatters: <TextInputFormatter>[
              FilteringTextInputFormatter.digitsOnly,
            ],
            onChanged: onChanged,
          ),
        ),
        const SizedBox(width: 6),
        SpringButton.icon(
          builder: (states) => IconButton.filledTonal(
            statesController: states,
            tooltip: increaseTooltip,
            onPressed: enabled && (current == null || current < max)
                ? () => _step(1)
                : null,
            icon: const Icon(Icons.add_rounded),
          ),
        ),
      ],
    );
  }
}

/// Optional foreground override for [ExpressiveLoadingIndicator] when mounted
/// inside a tinted control (such as [ExpressiveFab]) rather than on a page.
class ExpressiveIndicatorColor extends InheritedWidget {
  const ExpressiveIndicatorColor({
    super.key,
    required this.color,
    required super.child,
  });

  final Color color;

  static Color? maybeOf(BuildContext context) => context
      .dependOnInheritedWidgetOfExactType<ExpressiveIndicatorColor>()
      ?.color;

  @override
  bool updateShouldNotify(ExpressiveIndicatorColor oldWidget) =>
      color != oldWidget.color;
}

/// Material 3 Expressive loading indicator: a shape that morphs through the
/// standard sequence while rotating. Falls back to a still shape when the
/// platform asks to reduce motion.
class ExpressiveLoadingIndicator extends StatefulWidget {
  const ExpressiveLoadingIndicator({
    super.key,
    this.size = 48,
    this.color,
    this.contained = false,
    this.containerColor,
    this.semanticsLabel,
  });

  final double size;
  final Color? color;
  final bool contained;
  final Color? containerColor;
  final String? semanticsLabel;

  static final List<RoundedPolygon> sequence = <RoundedPolygon>[
    MaterialShapes.softBurst,
    MaterialShapes.cookie9Sided,
    MaterialShapes.pentagon,
    MaterialShapes.pill,
    MaterialShapes.sunny,
    MaterialShapes.cookie4Sided,
    MaterialShapes.oval,
  ];

  @override
  State<ExpressiveLoadingIndicator> createState() =>
      _ExpressiveLoadingIndicatorState();
}

class _ExpressiveLoadingIndicatorState extends State<ExpressiveLoadingIndicator>
    with SingleTickerProviderStateMixin {
  static const Duration _morph = Duration(milliseconds: 650);

  late final AnimationController _controller = AnimationController(
    vsync: this,
    duration: _morph * ExpressiveLoadingIndicator.sequence.length,
  );
  late final List<MaterialShapeBorder> _borders = <MaterialShapeBorder>[
    for (final shape in ExpressiveLoadingIndicator.sequence)
      MaterialShapeBorder(shape: shape),
  ];

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final reduce = MediaQuery.maybeDisableAnimationsOf(context) ?? false;
    if (reduce) {
      _controller.stop();
    } else if (!_controller.isAnimating) {
      _controller.repeat();
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final color =
        widget.color ??
        ExpressiveIndicatorColor.maybeOf(context) ??
        (widget.contained ? scheme.onPrimaryContainer : scheme.primary);
    final indicator = AnimatedBuilder(
      animation: _controller,
      builder: (context, _) {
        final count = _borders.length;
        final position = _controller.value * count;
        final index = position.floor() % count;
        final raw = position - index;
        final local = Curves.easeInOutCubic.transform(raw);
        // Rotation settles each quarter turn with a spatial spring overshoot;
        // the morph itself stays within its endpoints.
        final turn = SpringCurve.fastSpatial.transform(raw);
        final border = ShapeBorder.lerp(
          _borders[index],
          _borders[(index + 1) % count],
          local,
        )!;
        // A constant spin plus a quarter turn per morph, as in the spec.
        final angle =
            (_controller.value * 2 * math.pi) + (index + turn) * math.pi / 2;
        return Transform.rotate(
          angle: angle,
          child: DecoratedBox(
            decoration: ShapeDecoration(shape: border, color: color),
          ),
        );
      },
    );
    final inner = widget.contained ? widget.size * (38 / 48) : widget.size;
    return Semantics(
      label: widget.semanticsLabel,
      child: SizedBox.square(
        dimension: widget.size,
        child: widget.contained
            ? DecoratedBox(
                decoration: ShapeDecoration(
                  shape: const CircleBorder(),
                  color: widget.containerColor ?? scheme.primaryContainer,
                ),
                child: Center(
                  child: SizedBox.square(dimension: inner, child: indicator),
                ),
              )
            : indicator,
      ),
    );
  }
}

/// Material 3 Expressive split button menu entry.
class ExpressiveSplitMenuItem {
  const ExpressiveSplitMenuItem({
    required this.label,
    required this.onSelected,
    this.icon,
    this.destructive = false,
  });

  final String label;
  final VoidCallback onSelected;
  final IconData? icon;
  final bool destructive;
}

/// Handles both touch and accessibility activation on split buttons and FABs.
void toggleSplitMenu(MenuController controller, {bool? isOpen}) {
  HapticFeedback.selectionClick();
  if (isOpen ?? controller.isOpen) {
    controller.close();
  } else {
    controller.open();
  }
}

/// Material 3 Expressive split button: primary capsule + 2dp gap + morphing
/// trailing dropdown trigger with rotating chevron.
class ExpressiveSplitButton extends StatefulWidget {
  const ExpressiveSplitButton({
    super.key,
    required this.label,
    required this.onPressed,
    required this.items,
    this.icon,
    this.tonal = false,
    this.height = 48,
  });

  final String label;
  final Widget? icon;
  final VoidCallback? onPressed;
  final List<ExpressiveSplitMenuItem> items;
  final bool tonal;
  final double height;

  @override
  State<ExpressiveSplitButton> createState() => _ExpressiveSplitButtonState();
}

class _ExpressiveSplitButtonState extends State<ExpressiveSplitButton> {
  final MenuController _menuController = MenuController();
  bool _leadingPressed = false;
  bool _trailingPressed = false;
  bool _menuOpen = false;

  @override
  void didUpdateWidget(ExpressiveSplitButton oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.onPressed == null) _leadingPressed = false;
    if (widget.onPressed == null || widget.items.isEmpty) {
      _trailingPressed = false;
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

  Widget _segment({
    required bool trailing,
    required String label,
    required Color fill,
    required Color ink,
    required VoidCallback? onTap,
    required Widget child,
  }) {
    final pressed = trailing ? _trailingPressed : _leadingPressed;
    final open = trailing && _menuOpen;
    final full = widget.height / 2;
    final outer = pressed && !open ? 12.0 : full;
    final inner = open ? full : (pressed ? 4.0 : 6.0);
    return Semantics(
      container: true,
      button: true,
      enabled: onTap != null,
      label: label,
      onTap: onTap,
      excludeSemantics: true,
      child: SpringValue(
        value: pressed && !reduceMotion(context)
            ? (trailing ? 0.94 : 0.97)
            : 1.0,
        spring: SpringCurve.fastSpatial,
        builder: (context, scale, child) =>
            Transform.scale(scale: scale, child: child),
        child: SpringValue(
          value: outer,
          spring: SpringCurve.fastSpatial,
          builder: (context, outside, child) => SpringValue(
            value: inner,
            spring: SpringCurve.fastSpatial,
            builder: (context, inside, child) {
              final outerRadius = Radius.circular(outside.clamp(0.0, full));
              final innerRadius = Radius.circular(inside.clamp(0.0, full));
              return Material(
                color: fill,
                animationDuration: Duration.zero,
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadiusDirectional.horizontal(
                    start: trailing ? innerRadius : outerRadius,
                    end: trailing ? outerRadius : innerRadius,
                  ),
                ),
                clipBehavior: Clip.antiAlias,
                child: child,
              );
            },
            child: child,
          ),
          child: InkWell(
            onTap: onTap,
            highlightColor: Colors.transparent,
            splashColor: ink.withAlpha(26),
            hoverColor: ink.withAlpha(20),
            focusColor: ink.withAlpha(26),
            onHighlightChanged: onTap == null
                ? null
                : (value) => setState(() {
                    if (trailing) {
                      _trailingPressed = value;
                    } else {
                      _leadingPressed = value;
                    }
                  }),
            child: SizedBox(
              height: widget.height,
              width: trailing ? 48 : null,
              child: child,
            ),
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final reduced = reduceMotion(context);
    final enabled = widget.onPressed != null;
    final menuEnabled = enabled && widget.items.isNotEmpty;
    final background = !enabled
        ? scheme.onSurface.withAlpha(31)
        : widget.tonal
        ? scheme.secondaryContainer
        : scheme.primary;
    final foreground = !enabled
        ? scheme.onSurface.withAlpha(97)
        : widget.tonal
        ? scheme.onSecondaryContainer
        : scheme.onPrimary;

    void activate() {
      HapticFeedback.mediumImpact();
      widget.onPressed!();
    }

    final actions = <Widget>[
      for (final item in widget.items)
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
    ];

    return AnimatedTones(
      background: background,
      foreground: foreground,
      builder: (context, fill, ink) => Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Flexible(
            child: _segment(
              trailing: false,
              label: widget.label,
              fill: fill,
              ink: ink,
              onTap: enabled ? activate : null,
              child: Padding(
                padding: EdgeInsetsDirectional.fromSTEB(
                  widget.icon != null ? 18 : 22,
                  0,
                  18,
                  0,
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    if (widget.icon != null) ...[
                      IconTheme.merge(
                        data: IconThemeData(color: ink, size: 20),
                        child: widget.icon!,
                      ),
                      const SizedBox(width: 8),
                    ],
                    Flexible(
                      child: Text(
                        widget.label,
                        maxLines: 1,
                        softWrap: false,
                        overflow: TextOverflow.ellipsis,
                        style: theme.textTheme.labelLarge?.copyWith(
                          color: ink,
                          fontWeight: FontWeight.w600,
                          fontSize: 15,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
          const SizedBox(width: 2),
          MenuAnchor(
            controller: _menuController,
            animated: !reduced,
            onAnimationStatusChanged: _handleMenuStatus,
            menuChildren: actions,
            builder: (context, controller, child) => _segment(
              trailing: true,
              label: MaterialLocalizations.of(context).showMenuTooltip,
              fill: fill,
              ink: ink,
              onTap: menuEnabled
                  ? () => toggleSplitMenu(controller, isOpen: _menuOpen)
                  : null,
              child: Center(
                child: SpringValue(
                  value: _menuOpen ? 0.5 : 0.0,
                  spring: SpringCurve.fastSpatial,
                  builder: (context, turns, icon) =>
                      Transform.rotate(angle: turns * 2 * math.pi, child: icon),
                  child: Icon(
                    Icons.keyboard_arrow_down_rounded,
                    size: 22,
                    color: ink,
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

/// Small labeled statistic used on the task page.
class StatBlock extends StatelessWidget {
  const StatBlock({
    super.key,
    required this.icon,
    required this.label,
    required this.value,
    this.highlight = false,
  });

  final IconData icon;
  final String label;
  final String value;
  final bool highlight;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    return Semantics(
      label: '$label $value',
      excludeSemantics: true,
      child: SpringValue(
        value: highlight ? 1 : 0,
        spring: SpringCurve.defaultEffects,
        builder: (context, amount, _) {
          final t = amount.clamp(0.0, 1.0);
          final tint = Color.lerp(
            scheme.onSurfaceVariant,
            scheme.onTertiary,
            t,
          );
          final idleFill = scheme.brightness == Brightness.dark
              ? scheme.surfaceContainerLowest.withAlpha(150)
              : scheme.surfaceContainer.withAlpha(185);
          return Container(
            padding: const EdgeInsets.fromLTRB(16, 12, 16, 14),
            decoration: BoxDecoration(
              color: Color.lerp(idleFill, scheme.tertiary, t),
              borderRadius: BorderRadius.circular(20),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    Icon(icon, size: 16, color: tint),
                    const SizedBox(width: 6),
                    Flexible(
                      child: Text(
                        label,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: theme.textTheme.labelMedium?.copyWith(
                          color: tint,
                        ),
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 4),
                SpringBounce(
                  trigger: highlight ? value : null,
                  from: highlight ? 0.90 : 1,
                  animateOnMount: false,
                  child: FittedBox(
                    fit: BoxFit.scaleDown,
                    alignment: AlignmentDirectional.centerStart,
                    child: Text(
                      value,
                      maxLines: 1,
                      style: theme.textTheme.headlineSmall?.copyWith(
                        fontWeight: FontWeight.w800,
                        letterSpacing: -0.4,
                        fontFeatures: const [FontFeature.tabularFigures()],
                        color: Color.lerp(
                          scheme.onSurface,
                          scheme.onTertiary,
                          t,
                        ),
                      ),
                    ),
                  ),
                ),
              ],
            ),
          );
        },
      ),
    );
  }
}

/// Content column used by every page: width-limited, centered, and entering
/// with the Material 3 Expressive staggered cascade.
class PageColumn extends StatelessWidget {
  const PageColumn({super.key, required this.children, this.maxWidth = 760});

  final List<Widget> children;
  final double maxWidth;

  @override
  Widget build(BuildContext context) {
    return Center(
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: maxWidth),
        child: StaggeredEntrance(children: children),
      ),
    );
  }
}

/// Vertical gap between groups on a page.
const Widget groupGap = SizedBox(height: 24);
