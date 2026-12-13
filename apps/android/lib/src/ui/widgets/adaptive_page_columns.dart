import 'package:material_ui/material_ui.dart';

import 'motion.dart';

/// Keeps a single entrance and the same two column subtrees while resizing.
/// The first group leads the page. On wide screens a second group can move
/// underneath it, leaving the remaining groups in the trailing column.
class AdaptivePageColumns extends StatelessWidget {
  const AdaptivePageColumns({
    super.key,
    required this.children,
    this.secondLeadingIndex,
    this.leadingSpacing = 24,
  });

  final List<Widget> children;
  final int? secondLeadingIndex;
  final double leadingSpacing;

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final wide = constraints.maxWidth >= 860;
        final extra = wide ? secondLeadingIndex : null;
        return Center(
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: wide ? 1200 : 760),
            child: StaggeredEntrance(
              // Only actual groups take a slot in the cascade.
              step: const Duration(milliseconds: 90),
              layoutBuilder: (items) => Flex(
                direction: wide ? Axis.horizontal : Axis.vertical,
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 24,
                children: <Widget>[
                  Flexible(
                    flex: 5,
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      spacing: leadingSpacing,
                      children: <Widget>[
                        items.first,
                        if (extra != null) items[extra],
                      ],
                    ),
                  ),
                  Flexible(
                    flex: 6,
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      spacing: 24,
                      children: <Widget>[
                        for (var i = 1; i < items.length; i++)
                          if (i != extra)
                            KeyedSubtree(
                              key: ValueKey<int>(i),
                              child: items[i],
                            ),
                      ],
                    ),
                  ),
                ],
              ),
              children: children,
            ),
          ),
        );
      },
    );
  }
}
