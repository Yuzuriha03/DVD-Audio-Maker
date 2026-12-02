import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';

import '../../services/app_controller.dart';
import '../../theme/app_theme.dart';
import '../widgets/expressive.dart';
import '../widgets/log_panel.dart';
import '../widgets/motion.dart';
import '../widgets/wavy_progress.dart';

/// Progress, diagnostics, log and per-task actions.
class TaskSection extends StatefulWidget {
  const TaskSection({super.key, required this.controller});

  final AppController controller;

  @override
  State<TaskSection> createState() => _TaskSectionState();
}

class _TaskSectionState extends State<TaskSection> {
  AppController get controller => widget.controller;
  bool _issuesOnly = false;

  Future<void> _retryCleanup(BuildContext context) async {
    final outcome = await controller.retryDeliveryCleanup();
    if (!context.mounted) {
      return;
    }
    final strings = controller.strings;
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(
          outcome?.ok == true
              ? strings.statusDone
              : strings.cleanupFailedRetained,
        ),
      ),
    );
  }

  Future<void> _openOutput(BuildContext context) async {
    try {
      final opened = await controller.openOutputFolder();
      if (context.mounted && !opened) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text(controller.strings.noOutput)));
      }
    } catch (error) {
      if (context.mounted) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text(error.toString())));
      }
    }
  }

  String get _visibleLog {
    if (!_issuesOnly) {
      return controller.logText;
    }
    return controller.problemLogText;
  }

  Future<void> _copyLog(BuildContext context) async {
    await Clipboard.setData(ClipboardData(text: _visibleLog));
    if (context.mounted) {
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(controller.strings.logCopied)));
    }
  }

  Future<void> _exportLog(BuildContext context) async {
    final saved = await controller.exportLog();
    if (context.mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            saved
                ? controller.strings.logExported
                : controller.strings.logExportFailed,
          ),
        ),
      );
    }
  }

  void _openFullscreenLog(BuildContext context) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (context) =>
            LogViewerPage(controller: controller, issuesOnly: _issuesOnly),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final strings = controller.strings;
    final status = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        TaskStatusHero(
          controller: controller,
          onOpenOutput: () => _openOutput(context),
          onRetryCleanup: () => _retryCleanup(context),
        ),
        ..._notes(),
        if (controller.diagnostics.isNotEmpty) ...<Widget>[
          groupGap,
          SettingsGroup(
            title: strings.diagnosticsLabel,
            children: <Widget>[
              for (final item in controller.diagnostics)
                _DiagnosticTile(item: item),
            ],
          ),
        ],
      ],
    );
    final log = _LogCard(
      title: strings.sectionLog,
      text: _visibleLog,
      emptyLabel: strings.logEmpty,
      issuesOnly: _issuesOnly,
      allLabel: strings.logAll,
      issuesLabel: strings.onlyIssues,
      copyTooltip: strings.copyLog,
      exportTooltip: strings.exportLog,
      fullscreenTooltip: strings.logFullscreen,
      canExport: controller.logText.isNotEmpty,
      onIssuesOnly: (value) => setState(() => _issuesOnly = value),
      onCopy: () => _copyLog(context),
      onExport: () => _exportLog(context),
      onFullscreen: () => _openFullscreenLog(context),
    );
    return LayoutBuilder(
      builder: (context, constraints) {
        if (constraints.maxWidth >= 860) {
          return Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 1200),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  Expanded(flex: 5, child: status),
                  const SizedBox(width: 24),
                  Expanded(flex: 6, child: log),
                ],
              ),
            ),
          );
        }
        return PageColumn(children: <Widget>[status, groupGap, log]);
      },
    );
  }

  List<Widget> _notes() {
    final strings = controller.strings;
    final phase = controller.phase;
    final running = controller.isRunning;
    final notes = <Widget>[
      if (running)
        NoteCard(
          text: controller.cancelRequested
              ? strings.statusStopping
              : strings.runningHint,
          icon: Icons.sync_rounded,
        )
      else if (phase == TaskPhase.idle)
        NoteCard(text: strings.tasksIdleHint, icon: Icons.lightbulb_outline)
      else if (phase == TaskPhase.cancelled)
        NoteCard(
          text: strings.cancelledHint,
          icon: Icons.stop_circle_outlined,
          tone: NoteTone.warning,
        ),
      if (controller.deliveryCleanupPending && !running)
        NoteCard(
          text: controller.cleanupDetail.isEmpty
              ? strings.cleanupFailedRetained
              : '${strings.cleanupFailedRetained}\n'
                    '${controller.cleanupDetail}',
          icon: Icons.cleaning_services_outlined,
          tone: NoteTone.error,
        ),
      if (controller.initError != null)
        NoteCard(text: controller.initError!, tone: NoteTone.error),
    ];
    return <Widget>[
      for (final note in notes) ...<Widget>[const SizedBox(height: 12), note],
    ];
  }
}

/// Phase-colored summary: progress ring or loading shape while running, a
/// morphing status shape otherwise, the elapsed time and notice count, and the
/// actions for the current phase.
class TaskStatusHero extends StatelessWidget {
  const TaskStatusHero({
    super.key,
    required this.controller,
    required this.onOpenOutput,
    required this.onRetryCleanup,
  });

  final AppController controller;
  final VoidCallback onOpenOutput;
  final VoidCallback onRetryCleanup;

  static String formatElapsed(int seconds) {
    final hours = seconds ~/ 3600;
    final minutes = ((seconds ~/ 60) % 60).toString().padLeft(2, '0');
    final remainder = (seconds % 60).toString().padLeft(2, '0');
    return '$hours:$minutes:$remainder';
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final strings = controller.strings;
    final running = controller.isRunning;
    // The running flag is authoritative while a task is active.
    final phase = running ? TaskPhase.running : controller.phase;
    final (background, foreground) = switch (phase) {
      TaskPhase.running => (scheme.primaryContainer, scheme.onPrimaryContainer),
      TaskPhase.success => (
        scheme.tertiaryContainer,
        scheme.onTertiaryContainer,
      ),
      TaskPhase.failure => (scheme.errorContainer, scheme.onErrorContainer),
      TaskPhase.cancelled => (
        scheme.secondaryContainer,
        scheme.onSecondaryContainer,
      ),
      TaskPhase.idle => (scheme.surfaceContainerHigh, scheme.onSurface),
    };
    final detail = controller.progressText.isNotEmpty
        ? controller.progressText
        : controller.message;
    final problems = controller.problemCount;

    return AnimatedContainer(
      duration: const Duration(milliseconds: 450),
      curve: SpringCurve.defaultEffects,
      padding: const EdgeInsets.fromLTRB(20, 24, 20, 20),
      decoration: BoxDecoration(
        color: background,
        borderRadius: BorderRadius.circular(36),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          // Visuals swap with an Expressive scale-in on a spatial spring.
          Center(
            child: AnimatedSwitcher(
              duration: springDuration(context, SpringCurve.defaultSpatial),
              reverseDuration: springDuration(context, SpringCurve.fastEffects),
              // Linear base; the spring (with overshoot) drives only the
              // scale so opacity never leaves 0..1.
              switchInCurve: Curves.linear,
              switchOutCurve: SpringCurve.fastEffects,
              transitionBuilder: (child, animation) => FadeTransition(
                opacity: animation.drive(
                  CurveTween(curve: const Interval(0, 0.5)),
                ),
                child: ScaleTransition(
                  scale: animation.drive(
                    Tween<double>(
                      begin: 0.6,
                      end: 1,
                    ).chain(CurveTween(curve: SpringCurve.defaultSpatial)),
                  ),
                  child: child,
                ),
              ),
              child: KeyedSubtree(
                key: ValueKey<String>(_visualKey(phase)),
                child: _visual(context, phase),
              ),
            ),
          ),
          const SizedBox(height: 18),
          Semantics(
            liveRegion: true,
            child: AnimatedSwitcher(
              duration: springDuration(context, SpringCurve.defaultSpatial),
              switchInCurve: Curves.linear,
              switchOutCurve: SpringCurve.fastEffects,
              transitionBuilder: (child, animation) => FadeTransition(
                opacity: animation.drive(
                  CurveTween(curve: SpringCurve.defaultEffects),
                ),
                child: SlideTransition(
                  position: animation.drive(
                    Tween<Offset>(
                      begin: const Offset(0, 0.35),
                      end: Offset.zero,
                    ).chain(CurveTween(curve: SpringCurve.defaultSpatial)),
                  ),
                  child: child,
                ),
              ),
              child: Text(
                controller.statusText,
                key: ValueKey<String>(controller.statusText),
                textAlign: TextAlign.center,
                style: theme.textTheme.headlineSmall?.copyWith(
                  color: foreground,
                ),
              ),
            ),
          ),
          if (detail.isNotEmpty) ...<Widget>[
            const SizedBox(height: 6),
            Text(
              detail,
              textAlign: TextAlign.center,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: theme.textTheme.bodyMedium?.copyWith(
                color: foreground.withAlpha(210),
              ),
            ),
          ],
          const SizedBox(height: 18),
          Row(
            children: <Widget>[
              Expanded(
                child: StatBlock(
                  icon: Icons.timer_outlined,
                  label: strings.statElapsed,
                  value: formatElapsed(controller.elapsedSeconds),
                ),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: StatBlock(
                  icon: Icons.warning_amber_rounded,
                  label: strings.statNotices,
                  value: problems.toString(),
                  highlight: problems > 0,
                ),
              ),
            ],
          ),
          const SizedBox(height: 16),
          Wrap(
            alignment: WrapAlignment.center,
            spacing: 8,
            runSpacing: 8,
            children: <Widget>[
              if (running)
                FilledButton.tonalIcon(
                  onPressed: controller.cancelRequested
                      ? null
                      : () {
                          HapticFeedback.mediumImpact();
                          controller.cancel();
                        },
                  icon: const Icon(Icons.stop_rounded),
                  label: Text(strings.actionCancel),
                )
              else ...<Widget>[
                if (controller.deliveryCleanupPending)
                  FilledButton.tonalIcon(
                    onPressed: onRetryCleanup,
                    icon: const Icon(Icons.cleaning_services_outlined),
                    label: Text(strings.retryCleanup),
                  ),
                if (phase == TaskPhase.success)
                  FilledButton.icon(
                    onPressed: onOpenOutput,
                    icon: const Icon(Icons.folder_open_rounded),
                    label: Text(strings.actionOpenOutput),
                  )
                else
                  OutlinedButton.icon(
                    onPressed: onOpenOutput,
                    icon: const Icon(Icons.folder_open_rounded),
                    label: Text(strings.actionOpenOutput),
                  ),
              ],
            ],
          ),
        ],
      ),
    );
  }

  Widget _visual(BuildContext context, TaskPhase phase) {
    final scheme = Theme.of(context).colorScheme;
    final strings = controller.strings;
    if (phase == TaskPhase.running) {
      final percent = controller.progressPercent;
      if (percent == null) {
        return ExpressiveLoadingIndicator(
          size: 136,
          contained: true,
          containerColor: scheme.primary.withAlpha(40),
          color: scheme.primary,
          semanticsLabel: strings.progressLabel,
        );
      }
      return WavyCircularProgress(
        value: percent / 100,
        size: 176,
        strokeWidth: 12,
        color: scheme.primary,
        trackColor: scheme.primary.withAlpha(46),
        animating: !controller.cancelRequested,
        semanticsLabel: strings.progressLabel,
        semanticsValue: strings.progressPercent(percent),
        child: Text(
          strings.progressPercent(percent),
          style: Theme.of(context).textTheme.displaySmall?.copyWith(
            color: scheme.onPrimaryContainer,
            fontFeatures: const <FontFeature>[FontFeature.tabularFigures()],
          ),
        ),
      );
    }
    final (icon, shape, fill, ink) = switch (phase) {
      TaskPhase.success => (
        Icons.check_rounded,
        MaterialShapes.sunny,
        scheme.tertiary,
        scheme.onTertiary,
      ),
      TaskPhase.failure => (
        Icons.priority_high_rounded,
        MaterialShapes.softBurst,
        scheme.error,
        scheme.onError,
      ),
      TaskPhase.cancelled => (
        Icons.stop_rounded,
        MaterialShapes.pentagon,
        scheme.secondary,
        scheme.onSecondary,
      ),
      _ => (
        Icons.album_rounded,
        MaterialShapes.cookie9Sided,
        scheme.secondaryContainer,
        scheme.onSecondaryContainer,
      ),
    };
    return ShapeIcon(
      icon: icon,
      size: 112,
      iconSize: 52,
      shape: shape,
      background: fill,
      foreground: ink,
    );
  }

  String _visualKey(TaskPhase phase) {
    if (phase == TaskPhase.running) {
      return controller.progressPercent == null ? 'loading' : 'progress';
    }
    return phase.name;
  }
}

class _DiagnosticTile extends StatelessWidget {
  const _DiagnosticTile({required this.item});

  final AppDiagnostic item;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final warning = item.isWarning;
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 12, 16, 12),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Icon(
            warning ? Icons.warning_amber_rounded : Icons.error_outline_rounded,
            size: 20,
            color: warning ? scheme.tertiary : scheme.error,
          ),
          const SizedBox(width: 12),
          Expanded(
            child: SelectableText(
              item.code.isEmpty
                  ? item.message
                  : '${item.code}: ${item.message}',
              style: theme.textTheme.bodyMedium,
            ),
          ),
        ],
      ),
    );
  }
}

class _LogCard extends StatelessWidget {
  const _LogCard({
    required this.title,
    required this.text,
    required this.emptyLabel,
    required this.issuesOnly,
    required this.allLabel,
    required this.issuesLabel,
    required this.copyTooltip,
    required this.exportTooltip,
    required this.fullscreenTooltip,
    required this.canExport,
    required this.onIssuesOnly,
    required this.onCopy,
    required this.onExport,
    required this.onFullscreen,
  });

  final String title;
  final String text;
  final String emptyLabel;
  final bool issuesOnly;
  final String allLabel;
  final String issuesLabel;
  final String copyTooltip;
  final String exportTooltip;
  final String fullscreenTooltip;
  final bool canExport;
  final ValueChanged<bool> onIssuesOnly;
  final VoidCallback onCopy;
  final VoidCallback onExport;
  final VoidCallback onFullscreen;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    return Container(
      decoration: BoxDecoration(
        color: groupItemColor(scheme),
        borderRadius: BorderRadius.circular(28),
      ),
      padding: const EdgeInsets.fromLTRB(16, 10, 8, 16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(Icons.subject_rounded, size: 20),
              const SizedBox(width: 10),
              Expanded(
                child: Semantics(
                  header: true,
                  child: Text(title, style: theme.textTheme.titleMedium),
                ),
              ),
              IconButton(
                tooltip: copyTooltip,
                onPressed: text.isEmpty ? null : onCopy,
                icon: const Icon(Icons.copy_rounded),
              ),
              IconButton(
                tooltip: exportTooltip,
                onPressed: canExport ? onExport : null,
                icon: const Icon(Icons.download_rounded),
              ),
              IconButton(
                tooltip: fullscreenTooltip,
                onPressed: text.isEmpty ? null : onFullscreen,
                icon: const Icon(Icons.open_in_full_rounded),
              ),
            ],
          ),
          const SizedBox(height: 8),
          Padding(
            padding: const EdgeInsets.only(right: 8),
            child: SegmentedButton<bool>(
              showSelectedIcon: false,
              segments: <ButtonSegment<bool>>[
                ButtonSegment<bool>(value: false, label: Text(allLabel)),
                ButtonSegment<bool>(
                  value: true,
                  label: Text(issuesLabel),
                  icon: const Icon(Icons.filter_list_rounded),
                ),
              ],
              selected: <bool>{issuesOnly},
              onSelectionChanged: (selection) {
                HapticFeedback.selectionClick();
                onIssuesOnly(selection.first);
              },
            ),
          ),
          const SizedBox(height: 12),
          Padding(
            padding: const EdgeInsets.only(right: 8),
            child: LogPanel(text: text, emptyLabel: emptyLabel),
          ),
        ],
      ),
    );
  }
}
