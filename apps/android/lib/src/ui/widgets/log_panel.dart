import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../services/app_controller.dart';
import 'common.dart';
import 'expressive_navigation.dart';
import 'motion.dart';

/// Scrollable monospace log that follows the newest line unless the reader
/// has scrolled up.
class LogPanel extends StatelessWidget {
  const LogPanel({
    super.key,
    required this.text,
    required this.emptyLabel,
    this.issuesOnly = false,
    this.maxHeight = 320,
    this.expand = false,
    this.contentPadding = const EdgeInsets.all(14),
  });

  final String text;
  final String emptyLabel;
  final bool issuesOnly;
  final double maxHeight;

  /// Fills the available height instead of [maxHeight] (full-screen viewer).
  final bool expand;
  final EdgeInsetsGeometry contentPadding;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final empty = text.trim().isEmpty;
    final bounds = expand
        ? const BoxConstraints()
        : BoxConstraints(maxHeight: maxHeight, minHeight: 120);
    return Container(
      width: double.infinity,
      constraints: bounds,
      decoration: BoxDecoration(
        color: scheme.surfaceContainerHighest.withAlpha(140),
        borderRadius: BorderRadius.circular(18),
      ),
      clipBehavior: Clip.antiAlias,
      child: FadeThroughSwap(
        animateSize: !expand,
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          // Keep a bounded viewport on the outgoing layer. Only filter and
          // empty-state changes swap views; appends update the current list.
          key: ValueKey((empty, !empty && issuesOnly)),
          constraints: bounds,
          child: empty
              ? Center(
                  heightFactor: expand ? null : 1,
                  child: Padding(
                    padding: const EdgeInsets.all(20),
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      children: <Widget>[
                        Icon(
                          Icons.notes_rounded,
                          size: 32,
                          color: scheme.onSurfaceVariant.withAlpha(150),
                        ),
                        const SizedBox(height: 8),
                        Text(
                          emptyLabel,
                          textAlign: TextAlign.center,
                          style: theme.textTheme.bodyMedium?.copyWith(
                            color: scheme.onSurfaceVariant,
                          ),
                        ),
                      ],
                    ),
                  ),
                )
              : _LogLines(
                  text: text,
                  expand: expand,
                  contentPadding: contentPadding,
                ),
        ),
      ),
    );
  }
}

/// The old filter can still be fading out while the new list is measured.
/// Each mounted list owns its controller, selection and current snapshot.
class _LogLines extends StatefulWidget {
  const _LogLines({
    required this.text,
    required this.expand,
    required this.contentPadding,
  });

  final String text;
  final bool expand;
  final EdgeInsetsGeometry contentPadding;

  @override
  State<_LogLines> createState() => _LogLinesState();
}

class _LogLinesState extends State<_LogLines> {
  final _scroll = ScrollController(keepScrollOffset: false);
  late List<String> _lines = widget.text.trim().split('\n');

  @override
  void initState() {
    super.initState();
    _jumpToEnd();
  }

  void _jumpToEnd() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !_scroll.hasClients) {
        return;
      }
      final position = _scroll.position;
      if (!position.isScrollingNotifier.value && position.extentAfter > 0) {
        position.jumpTo(position.maxScrollExtent);
      }
    });
  }

  @override
  void didUpdateWidget(covariant _LogLines oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.text != oldWidget.text) {
      final previous = oldWidget.text;
      if (widget.text.length > previous.length &&
          widget.text.startsWith('\n', previous.length) &&
          widget.text.startsWith(previous) &&
          previous.trimRight().length == previous.length) {
        final appended = widget.text.substring(previous.length + 1).trimRight();
        if (appended.isNotEmpty) {
          _lines.addAll(appended.split('\n'));
        }
      } else {
        _lines = widget.text.trim().split('\n');
      }
      if (!_scroll.hasClients || _scroll.position.extentAfter <= 120) {
        _jumpToEnd();
      }
    }
  }

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final style = logTextStyle(context);
    final lines = _lines;
    return Scrollbar(
      controller: _scroll,
      child: SelectionArea(
        child: ListView.builder(
          controller: _scroll,
          shrinkWrap: !widget.expand && lines.length <= 16,
          padding: widget.contentPadding,
          itemCount: lines.length,
          itemBuilder: (context, index) => Text(lines[index], style: style),
        ),
      ),
    );
  }
}

/// Full-screen, live-updating view of the task log with a floating MD3E toolbar.
class LogViewerPage extends StatefulWidget {
  const LogViewerPage({
    super.key,
    required this.controller,
    this.issuesOnly = false,
    this.onIssuesOnlyChanged,
  });

  final AppController controller;
  final bool issuesOnly;
  final ValueChanged<bool>? onIssuesOnlyChanged;

  @override
  State<LogViewerPage> createState() => _LogViewerPageState();
}

class _LogViewerPageState extends State<LogViewerPage> {
  late bool _issuesOnly = widget.issuesOnly;

  void _showSnackBar(BuildContext context, String message) {
    final bottomInset = MediaQuery.paddingOf(context).bottom;
    final messenger = ScaffoldMessenger.of(context);
    messenger.hideCurrentSnackBar();
    messenger.showSnackBar(
      SnackBar(
        behavior: SnackBarBehavior.floating,
        margin: EdgeInsets.fromLTRB(16, 0, 16, 84 + bottomInset),
        content: Text(message),
      ),
    );
  }

  Widget _toolbar(BuildContext context, String text) {
    final controller = widget.controller;
    final strings = controller.strings;
    return ExpressiveFloatingToolbar(
      actions: <ExpressiveToolbarAction>[
        ExpressiveToolbarAction(
          icon: Icons.filter_list_rounded,
          selectedIcon: Icons.check_rounded,
          label: strings.onlyIssues,
          selected: _issuesOnly,
          showLabel: true,
          onPressed: () {
            final next = !_issuesOnly;
            setState(() => _issuesOnly = next);
            widget.onIssuesOnlyChanged?.call(next);
          },
        ),
        ExpressiveToolbarAction(
          icon: Icons.copy_rounded,
          label: strings.copyLog,
          onPressed: text.isEmpty
              ? null
              : () async {
                  await Clipboard.setData(ClipboardData(text: text));
                  if (context.mounted) {
                    _showSnackBar(context, strings.logCopied);
                  }
                },
        ),
        ExpressiveToolbarAction(
          icon: Icons.download_rounded,
          label: strings.exportLog,
          onPressed: controller.logText.isEmpty
              ? null
              : () async {
                  try {
                    final saved = await controller.exportLog();
                    if (context.mounted && saved) {
                      _showSnackBar(context, strings.logExported);
                    }
                  } catch (_) {
                    if (context.mounted) {
                      _showSnackBar(context, strings.logExportFailed);
                    }
                  }
                },
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final controller = widget.controller;
    final bottomInset = MediaQuery.paddingOf(context).bottom;
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        final strings = controller.strings;
        final scheme = Theme.of(context).colorScheme;
        final text = _issuesOnly
            ? controller.problemLogText
            : controller.logText;
        return Scaffold(
          backgroundColor: scheme.surfaceContainer,
          appBar: AppBar(
            backgroundColor: scheme.surfaceContainer,
            title: Text(strings.sectionLog),
          ),
          body: SafeArea(
            top: false,
            bottom: false,
            child: Padding(
              padding: const EdgeInsets.fromLTRB(12, 0, 12, 12),
              child: SizedBox.expand(
                child: Stack(
                  alignment: Alignment.bottomCenter,
                  children: <Widget>[
                    Positioned.fill(
                      child: LogPanel(
                        text: text,
                        emptyLabel: strings.logEmpty,
                        issuesOnly: _issuesOnly,
                        expand: true,
                        contentPadding: EdgeInsets.fromLTRB(
                          14,
                          14,
                          14,
                          96 + bottomInset,
                        ),
                      ),
                    ),
                    StaggeredEntrance(
                      distance: 28,
                      layoutBuilder: (items) => items.single,
                      children: <Widget>[
                        SafeArea(
                          top: false,
                          child: Padding(
                            padding: const EdgeInsets.only(bottom: 12),
                            child: _toolbar(context, text),
                          ),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}
