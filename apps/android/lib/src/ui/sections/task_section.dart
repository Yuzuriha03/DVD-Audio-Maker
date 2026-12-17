import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';

import '../../services/app_controller.dart';
import '../../theme/app_theme.dart';
import '../widgets/adaptive_page_columns.dart';
import '../widgets/expressive.dart';
import '../widgets/log_panel.dart';
import '../widgets/motion.dart';
import '../widgets/spring_button.dart';
import '../widgets/wavy_progress.dart';

/// Progress, diagnostics, log and per-task actions.
class TaskSection extends StatefulWidget {
  const TaskSection({
    super.key,
    required this.controller,
    this.onResumeBuild,
    this.onRestartBuild,
  });

  final AppController controller;
  final VoidCallback? onResumeBuild;
  final VoidCallback? onRestartBuild;

  @override
  State<TaskSection> createState() => _TaskSectionState();
}

class _TaskSectionState extends State<TaskSection> {
  AppController get controller => widget.controller;
  bool _issuesOnly = false;
  String _query = '';

  void _setQuery(String value) {
    if (_query != value) {
      setState(() => _query = value);
    }
  }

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
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(controller.strings.noOutput)));
      }
    } catch (error) {
      if (context.mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(error.toString())));
      }
    }
  }

  LogViewData get _visibleView =>
      resolveLogView(controller, issuesOnly: _issuesOnly, query: _query);

  Future<void> _copyLog(BuildContext context) async {
    await Clipboard.setData(ClipboardData(text: _visibleView.text));
    if (context.mounted) {
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(controller.strings.logCopied)));
    }
  }

  Future<void> _exportLog(BuildContext context) async {
    try {
      final saved = await controller.exportLog();
      if (context.mounted && saved) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text(controller.strings.logExported)));
      }
    } catch (_) {
      if (context.mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text(controller.strings.logExportFailed)),
        );
      }
    }
  }

  void _openFullscreenLog(BuildContext context) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        allowSnapshotting: false,
        builder: (context) => LogViewerPage(
          controller: controller,
          issuesOnly: _issuesOnly,
          query: _query,
          onIssuesOnlyChanged: (value) {
            if (mounted && _issuesOnly != value) {
              setState(() => _issuesOnly = value);
            }
          },
          onQueryChanged: (value) {
            if (mounted && _query != value) {
              setState(() => _query = value);
            }
          },
        ),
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
          onResumeBuild: widget.onResumeBuild,
          onRestartBuild: widget.onRestartBuild,
        ),
        ..._notes(),
        AnimatedReveal(
          visible: controller.diagnostics.isNotEmpty,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              groupGap,
              SettingsGroup(
                title: strings.diagnosticsLabel,
                animateRows: true,
                children: <Widget>[
                  for (final item in controller.diagnostics)
                    _DiagnosticTile(item: item),
                ],
              ),
            ],
          ),
        ),
      ],
    );
    final query = _query.trim();
    final emptyLabel = query.isNotEmpty
        ? strings.logEmptySearch
        : _issuesOnly
        ? strings.logEmptyIssues
        : strings.logEmpty;
    final log = _LogCard(
      title: strings.sectionLog,
      view: _visibleView,
      emptyLabel: emptyLabel,
      issuesOnly: _issuesOnly,
      query: _query,
      searchPlaceholder: strings.logSearchPlaceholder,
      clearSearch: strings.clearSearch,
      onQueryChanged: _setQuery,
      allLabel: strings.logAll,
      issuesLabel: strings.onlyIssues,
      copyTooltip: strings.copyLog,
      exportTooltip: strings.exportLog,
      fullscreenTooltip: strings.logFullscreen,
      canExport: controller.hasLog,
      onIssuesOnly: (value) => setState(() => _issuesOnly = value),
      onCopy: () => _copyLog(context),
      onExport: () => _exportLog(context),
      onFullscreen: () => _openFullscreenLog(context),
    );
    return AdaptivePageColumns(children: <Widget>[status, log]);
  }

  List<Widget> _notes() {
    final strings = controller.strings;
    final phase = controller.phase;
    final running = controller.isRunning;
    final Widget? primaryNote = running
        ? NoteCard(
            text: controller.cancelRequested
                ? strings.statusStopping
                : strings.runningHint,
            icon: Icons.sync_rounded,
            animateText: true,
          )
        : phase == TaskPhase.idle
        ? NoteCard(
            text: strings.tasksIdleHint,
            icon: Icons.lightbulb_outline,
            animateText: true,
          )
        : phase == TaskPhase.cancelled
        ? NoteCard(
            text: strings.cancelledHint,
            icon: Icons.stop_circle_outlined,
            tone: NoteTone.warning,
            animateText: true,
          )
        : null;
    final cleanupNote = controller.deliveryCleanupPending && !running
        ? NoteCard(
            text: controller.cleanupDetail.isEmpty
                ? strings.cleanupFailedRetained
                : '${strings.cleanupFailedRetained}\n${controller.cleanupDetail}',
            icon: Icons.cleaning_services_outlined,
            tone: NoteTone.error,
            animateText: true,
          )
        : null;
    final initError = controller.initError;
    final initNote = initError == null
        ? null
        : NoteCard(text: initError, tone: NoteTone.error, animateText: true);

    // Each slot keeps its own outgoing content and collapses its gap with it.
    return <Widget>[
      for (final note in [primaryNote, cleanupNote, initNote])
        AnimatedReveal(
          visible: note != null,
          child: Padding(
            padding: const EdgeInsets.only(top: 12),
            child: note ?? const SizedBox.shrink(),
          ),
        ),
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
    this.onResumeBuild,
    this.onRestartBuild,
  });

  final AppController controller;
  final VoidCallback onOpenOutput;
  final VoidCallback onRetryCleanup;
  final VoidCallback? onResumeBuild;
  final VoidCallback? onRestartBuild;

  // Track counts change more frequently than a stage transition can finish.
  static final _counter = RegExp(r'[0-9]+');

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
    final canSplitResume =
        !running &&
        controller.hasUnfinishedProgress &&
        onResumeBuild != null &&
        onRestartBuild != null;

    final visual = FadeThroughSwap(
      animateSize: true,
      clipBehavior: Clip.none,
      alignment: Alignment.center,
      enterOffset: Offset.zero,
      enterScale: 0.88,
      exitScale: 0.92,
      child: KeyedSubtree(
        key: ValueKey<String>(_visualKey(phase)),
        child: Center(child: _visual(context, phase)),
      ),
    );
    final status = Semantics(
      liveRegion: true,
      child: FadeThroughSwap(
        animateSize: true,
        alignment: Alignment.center,
        enterOffset: const Offset(0, 8),
        child: Text(
          controller.statusText,
          key: ValueKey<String>(controller.statusText),
          textAlign: TextAlign.center,
        ),
      ),
    );
    final description = AnimatedReveal(
      visible: detail.isNotEmpty,
      alignment: Alignment.topCenter,
      child: Padding(
        padding: const EdgeInsets.only(top: 6),
        child: Semantics(
          liveRegion: !running,
          child: AnimatedSize(
            duration: springDuration(context, SpringCurve.defaultSpatial),
            curve: SpringCurve.defaultSpatial,
            alignment: Alignment.topCenter,
            child: FadeThroughSwap(
              alignment: Alignment.center,
              enterOffset: const Offset(0, 4),
              child: Text(
                detail,
                key: ValueKey((
                  phase,
                  running ? detail.replaceAll(_counter, '#') : detail,
                )),
                textAlign: TextAlign.center,
                maxLines: running ? 1 : 3,
                overflow: TextOverflow.ellipsis,
              ),
            ),
          ),
        ),
      ),
    );
    final statistics = Row(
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
    );
    final canOpenOutput = controller.settings.finalTreeUri.isNotEmpty;
    final actions = FadeThroughSwap(
      animateSize: true,
      alignment: Alignment.center,
      enterOffset: const Offset(0, 6),
      child: KeyedSubtree(
        key: ValueKey<String>(_actionsKey(phase, canSplitResume)),
        child: Wrap(
          alignment: WrapAlignment.center,
          spacing: 8,
          runSpacing: 8,
          children: <Widget>[
            if (running)
              SpringButton(
                builder: (states) => FilledButton.tonalIcon(
                  statesController: states,
                  onPressed: controller.cancelRequested
                      ? null
                      : () {
                          HapticFeedback.mediumImpact();
                          controller.cancel();
                        },
                  icon: const Icon(Icons.stop_rounded),
                  label: Text(strings.actionCancel),
                ),
              )
            else ...<Widget>[
              if (controller.deliveryCleanupPending)
                SpringButton(
                  builder: (states) => FilledButton.tonalIcon(
                    statesController: states,
                    onPressed: onRetryCleanup,
                    icon: const Icon(Icons.cleaning_services_outlined),
                    label: Text(strings.retryCleanup),
                  ),
                ),
              if (canSplitResume)
                ExpressiveSplitButton(
                  key: const ValueKey<String>('task-resume-split'),
                  icon: const Icon(Icons.play_arrow_rounded, size: 20),
                  label: strings.buildContinue,
                  onPressed: onResumeBuild,
                  items: <ExpressiveSplitMenuItem>[
                    ExpressiveSplitMenuItem(
                      icon: Icons.replay_rounded,
                      label: strings.buildRestart,
                      onSelected: onRestartBuild!,
                    ),
                  ],
                ),
              if (phase == TaskPhase.success)
                SpringButton(
                  builder: (states) => FilledButton.icon(
                    statesController: states,
                    onPressed: canOpenOutput ? onOpenOutput : null,
                    icon: const Icon(Icons.folder_open_rounded),
                    label: Text(strings.actionOpenOutput),
                  ),
                )
              else
                SpringButton(
                  builder: (states) => OutlinedButton.icon(
                    statesController: states,
                    onPressed: canOpenOutput ? onOpenOutput : null,
                    icon: const Icon(Icons.folder_open_rounded),
                    label: Text(strings.actionOpenOutput),
                  ),
                ),
            ],
          ],
        ),
      ),
    );

    // Both fading labels inherit the same tone while the surface changes.
    return AnimatedTones(
      background: background,
      foreground: foreground,
      spring: SpringCurve.defaultEffects,
      builder: (context, fill, ink) => Container(
        padding: const EdgeInsets.fromLTRB(20, 24, 20, 20),
        decoration: BoxDecoration(
          color: fill,
          borderRadius: BorderRadius.circular(36),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            visual,
            const SizedBox(height: 18),
            DefaultTextStyle.merge(
              style: theme.textTheme.headlineSmall?.copyWith(color: ink),
              child: status,
            ),
            DefaultTextStyle.merge(
              style: theme.textTheme.bodyMedium?.copyWith(
                color: ink.withAlpha(210),
              ),
              child: description,
            ),
            const SizedBox(height: 18),
            statistics,
            const SizedBox(height: 16),
            actions,
          ],
        ),
      ),
    );
  }

  Widget _visual(BuildContext context, TaskPhase phase) {
    final scheme = Theme.of(context).colorScheme;
    final strings = controller.strings;
    if (phase == TaskPhase.running) {
      final percent = controller.progressPercent;
      if (percent == null) {
        return SizedBox.square(
          dimension: 176,
          child: Center(
            child: ExpressiveLoadingIndicator(
              size: 136,
              contained: true,
              containerColor: scheme.primary.withAlpha(40),
              color: scheme.primary,
              semanticsLabel: strings.progressLabel,
            ),
          ),
        );
      }
      final fraction = controller.progressFraction ?? (percent / 100);
      return WavyCircularProgress(
        value: fraction,
        size: 176,
        strokeWidth: 12,
        color: scheme.primary,
        trackColor: scheme.primary.withAlpha(46),
        animating: !controller.cancelRequested,
        semanticsLabel: strings.progressLabel,
        semanticsValue: strings.progressPercent(percent),
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: FittedBox(
            fit: BoxFit.scaleDown,
            child: Text(
              strings.progressPercent(percent),
              maxLines: 1,
              style: Theme.of(context).textTheme.displaySmall?.copyWith(
                color: scheme.onPrimaryContainer,
                fontWeight: FontWeight.w800,
                letterSpacing: -1.0,
                fontFeatures: const <FontFeature>[FontFeature.tabularFigures()],
              ),
            ),
          ),
        ),
      );
    }
    final (icon, shape, fill, ink) = switch (phase) {
      TaskPhase.success => (
        Icons.check_rounded,
        MaterialShapes.cookie12Sided,
        scheme.tertiary,
        scheme.onTertiary,
      ),
      TaskPhase.failure => (
        Icons.priority_high_rounded,
        MaterialShapes.cookie4Sided,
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

  String _actionsKey(TaskPhase phase, bool canSplitResume) {
    if (phase == TaskPhase.running) {
      return 'running';
    }
    return 'idle-${phase.name}-${controller.deliveryCleanupPending}-$canSplitResume';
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
    final info = item.isInfo;
    final icon = warning
        ? Icons.warning_amber_rounded
        : info
        ? Icons.info_outline_rounded
        : Icons.error_outline_rounded;
    final color = warning
        ? scheme.tertiary
        : info
        ? scheme.onSurfaceVariant
        : scheme.error;
    return FadeThroughSwap(
      animateSize: true,
      child: Padding(
        key: ValueKey((item.code, item.message, item.severity)),
        padding: const EdgeInsets.fromLTRB(16, 12, 16, 12),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Icon(icon, size: 20, color: color),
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
      ),
    );
  }
}

class _LogCard extends StatelessWidget {
  const _LogCard({
    required this.title,
    required this.view,
    required this.emptyLabel,
    required this.issuesOnly,
    required this.query,
    required this.searchPlaceholder,
    required this.clearSearch,
    required this.onQueryChanged,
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
  final LogViewData view;
  final String emptyLabel;
  final bool issuesOnly;
  final String query;
  final String searchPlaceholder;
  final String clearSearch;
  final ValueChanged<String> onQueryChanged;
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
              SpringButton.icon(
                builder: (states) => IconButton(
                  statesController: states,
                  tooltip: copyTooltip,
                  onPressed: view.isEmpty ? null : onCopy,
                  icon: const Icon(Icons.copy_rounded),
                ),
              ),
              SpringButton.icon(
                builder: (states) => IconButton(
                  statesController: states,
                  tooltip: exportTooltip,
                  onPressed: canExport ? onExport : null,
                  icon: const Icon(Icons.download_rounded),
                ),
              ),
              SpringButton.icon(
                builder: (states) => IconButton(
                  statesController: states,
                  tooltip: fullscreenTooltip,
                  onPressed: canExport ? onFullscreen : null,
                  icon: const Icon(Icons.open_in_full_rounded),
                ),
              ),
            ],
          ),
          const SizedBox(height: 8),
          Padding(
            padding: const EdgeInsets.only(right: 8),
            child: LogSearchField(
              fieldKey: const ValueKey<String>('inline-log-search'),
              query: query,
              placeholder: searchPlaceholder,
              clearLabel: clearSearch,
              onChanged: onQueryChanged,
            ),
          ),
          const SizedBox(height: 10),
          Padding(
            padding: const EdgeInsets.only(right: 8),
            child: ConnectedButtonGroup<bool>(
              key: const ValueKey<String>('log-filter-group'),
              values: const <bool>[false, true],
              labels: <String>[allLabel, issuesLabel],
              icons: const <IconData?>[null, Icons.filter_list_rounded],
              selected: issuesOnly,
              onSelected: onIssuesOnly,
            ),
          ),
          const SizedBox(height: 12),
          Padding(
            padding: const EdgeInsets.only(right: 8),
            child: LogPanel(
              view: view,
              emptyLabel: emptyLabel,
              issuesOnly: issuesOnly,
            ),
          ),
        ],
      ),
    );
  }
}
