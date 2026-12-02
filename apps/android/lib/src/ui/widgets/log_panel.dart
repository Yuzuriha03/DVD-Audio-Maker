import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../services/app_controller.dart';
import 'common.dart';

/// Scrollable monospace log that follows the newest line unless the reader
/// has scrolled up.
class LogPanel extends StatefulWidget {
  const LogPanel({
    super.key,
    required this.text,
    required this.emptyLabel,
    this.maxHeight = 320,
    this.expand = false,
  });

  final String text;
  final String emptyLabel;
  final double maxHeight;

  /// Fills the available height instead of [maxHeight] (full-screen viewer).
  final bool expand;

  @override
  State<LogPanel> createState() => _LogPanelState();
}

class _LogPanelState extends State<LogPanel> {
  final ScrollController _scroll = ScrollController();
  bool _followTail = true;

  @override
  void initState() {
    super.initState();
    _scroll.addListener(_onScroll);
    if (widget.expand) {
      _jumpToEnd();
    }
  }

  void _onScroll() {
    if (!_scroll.hasClients) {
      return;
    }
    final position = _scroll.position;
    _followTail = position.maxScrollExtent - position.pixels <= 120;
  }

  void _jumpToEnd() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !_scroll.hasClients) {
        return;
      }
      _scroll.jumpTo(_scroll.position.maxScrollExtent);
    });
  }

  @override
  void didUpdateWidget(covariant LogPanel oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.text != oldWidget.text && widget.text.isNotEmpty) {
      if (_scroll.hasClients) {
        final position = _scroll.position;
        _followTail = position.maxScrollExtent - position.pixels <= 120;
      }
      if (_followTail) {
        _jumpToEnd();
      }
    }
  }

  @override
  void dispose() {
    _scroll.removeListener(_onScroll);
    _scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final text = widget.text.trim();
    final Widget body;
    if (text.isEmpty) {
      body = Center(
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
                widget.emptyLabel,
                textAlign: TextAlign.center,
                style: theme.textTheme.bodyMedium?.copyWith(
                  color: scheme.onSurfaceVariant,
                ),
              ),
            ],
          ),
        ),
      );
    } else {
      body = Scrollbar(
        controller: _scroll,
        child: SingleChildScrollView(
          controller: _scroll,
          padding: const EdgeInsets.all(14),
          child: SelectableText(text, style: logTextStyle(context)),
        ),
      );
    }
    return Container(
      width: double.infinity,
      constraints: widget.expand
          ? null
          : BoxConstraints(maxHeight: widget.maxHeight, minHeight: 120),
      decoration: BoxDecoration(
        color: scheme.surfaceContainerHighest.withAlpha(140),
        borderRadius: BorderRadius.circular(18),
      ),
      clipBehavior: Clip.antiAlias,
      child: body,
    );
  }
}

/// Full-screen, live-updating view of the task log.
class LogViewerPage extends StatefulWidget {
  const LogViewerPage({
    super.key,
    required this.controller,
    this.issuesOnly = false,
  });

  final AppController controller;
  final bool issuesOnly;

  @override
  State<LogViewerPage> createState() => _LogViewerPageState();
}

class _LogViewerPageState extends State<LogViewerPage> {
  late bool _issuesOnly = widget.issuesOnly;

  @override
  Widget build(BuildContext context) {
    final controller = widget.controller;
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        final strings = controller.strings;
        final text = _issuesOnly
            ? controller.problemLogText
            : controller.logText;
        return Scaffold(
          appBar: AppBar(
            title: Text(strings.sectionLog),
            actions: <Widget>[
              IconButton(
                tooltip: strings.onlyIssues,
                isSelected: _issuesOnly,
                onPressed: () => setState(() => _issuesOnly = !_issuesOnly),
                icon: const Icon(Icons.filter_list_rounded),
              ),
              IconButton(
                tooltip: strings.copyLog,
                onPressed: text.isEmpty
                    ? null
                    : () async {
                        await Clipboard.setData(ClipboardData(text: text));
                        if (context.mounted) {
                          ScaffoldMessenger.of(context).showSnackBar(
                            SnackBar(content: Text(strings.logCopied)),
                          );
                        }
                      },
                icon: const Icon(Icons.copy_rounded),
              ),
              const SizedBox(width: 4),
            ],
          ),
          body: SafeArea(
            top: false,
            child: Padding(
              padding: const EdgeInsets.fromLTRB(12, 0, 12, 12),
              child: LogPanel(
                text: text,
                emptyLabel: strings.logEmpty,
                expand: true,
              ),
            ),
          ),
        );
      },
    );
  }
}
