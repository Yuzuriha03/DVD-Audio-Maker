import 'package:material_ui/material_ui.dart';

import '../localization/app_strings.dart';
import '../services/update_service.dart';
import '../theme/app_theme.dart';
import 'widgets/motion.dart';
import 'widgets/spring_button.dart';

/// Shows the clickable in-app update notice (when a system notification could
/// not be posted) or live progress for an in-app background APK download.
/// With no update activity the child is returned untouched.
class UpdateHost extends StatelessWidget {
  const UpdateHost({
    super.key,
    required this.service,
    required this.strings,
    required this.child,
  });

  final UpdateService service;
  final AppStrings strings;
  final Widget child;

  Future<void> _startDownload() async {
    await service.startNoticeDownload(strings);
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: service,
      builder: (context, _) {
        final phase = service.downloadPhase;
        final downloadActive = phase != UpdateDownloadPhase.idle;
        final version = downloadActive
            ? (service.downloadVersion ?? service.noticeVersion)
            : service.noticeVersion;
        final visible =
            (downloadActive || service.inAppNotice) && version != null;
        final theme = Theme.of(context);
        final scheme = theme.colorScheme;
        final media = MediaQuery.of(context);
        final content = AnimatedReveal(
          visible: visible,
          layoutBuilder: (context, progress, banner) {
            final consumed = media.padding.top * progress.clamp(0.0, 1.0);
            return Column(
              children: [
                banner,
                Expanded(
                  child: MediaQuery(
                    data: media.copyWith(
                      padding: media.padding.copyWith(
                        top: media.padding.top - consumed,
                      ),
                      viewPadding: media.viewPadding.copyWith(
                        top: (media.viewPadding.top - consumed).clamp(
                          0.0,
                          double.infinity,
                        ),
                      ),
                    ),
                    child: child,
                  ),
                ),
              ],
            );
          },
          child: version == null
              ? const SizedBox.shrink()
              : _buildBanner(context, theme, scheme, media, phase, version),
        );
        return LayoutBuilder(
          builder: (context, constraints) => SpringValue(
            value: constraints.maxWidth >= 600 ? 1 : 0,
            spring: SpringCurve.defaultEffects,
            child: content,
            builder: (context, value, child) => ColoredBox(
              color: Color.lerp(
                scheme.surfaceContainer,
                scheme.surfaceContainerHigh,
                value.clamp(0.0, 1.0),
              )!,
              child: child,
            ),
          ),
        );
      },
    );
  }

  Widget _buildBanner(
    BuildContext context,
    ThemeData theme,
    ColorScheme scheme,
    MediaQueryData media,
    UpdateDownloadPhase phase,
    String version,
  ) {
    final isDownloading =
        phase == UpdateDownloadPhase.downloading ||
        phase == UpdateDownloadPhase.verifying;
    final progress = phase == UpdateDownloadPhase.verifying
        ? null
        : service.downloadProgress;
    final String label;
    final String actionLabel;
    final VoidCallback actionCallback;
    final VoidCallback? dismissCallback;
    final IconData icon;
    switch (phase) {
      case UpdateDownloadPhase.idle:
        icon = Icons.system_update_rounded;
        label = strings.updateAvailable(version);
        actionLabel = strings.updateDownload;
        actionCallback = _startDownload;
        dismissCallback = service.dismissInAppNotice;
      case UpdateDownloadPhase.downloading:
        icon = Icons.downloading_rounded;
        final pct = progress != null ? ' ${(progress * 100).round()}%' : '';
        label = '${strings.updateDownloading(version)}$pct';
        actionLabel = strings.cancel;
        actionCallback = () => service.cancelDownload();
        dismissCallback = null;
      case UpdateDownloadPhase.verifying:
        icon = Icons.verified_outlined;
        label = strings.updateVerifying(version);
        actionLabel = strings.cancel;
        actionCallback = () => service.cancelDownload();
        dismissCallback = null;
      case UpdateDownloadPhase.permissionRequired:
        icon = Icons.security_update_warning_rounded;
        label = strings.updatePermissionRequired;
        actionLabel = strings.updateInstall;
        actionCallback = () => service.installDownloadedUpdate();
        dismissCallback = service.dismissDownloadBanner;
      case UpdateDownloadPhase.ready:
      case UpdateDownloadPhase.installing:
        icon = Icons.install_mobile_rounded;
        label = strings.updateReadyText(version);
        actionLabel = strings.updateInstall;
        actionCallback = () => service.installDownloadedUpdate();
        dismissCallback = service.dismissDownloadBanner;
      case UpdateDownloadPhase.failed:
        icon = Icons.error_outline_rounded;
        label = strings.updateDownloadFailed;
        actionLabel = strings.updateRetry;
        actionCallback = () => service.retryDownload(strings);
        dismissCallback = service.dismissDownloadBanner;
    }

    return SafeArea(
      bottom: false,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(12, 8, 12, 0),
        child: Material(
          color: scheme.tertiaryContainer,
          animationDuration: Duration.zero,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(24),
          ),
          child: Padding(
            padding: const EdgeInsets.fromLTRB(16, 8, 6, 8),
            child: LayoutBuilder(
              builder: (context, constraints) {
                final textScale = media.textScaler.scale(14) / 14;
                final stackAction =
                    constraints.maxWidth < 380 || textScale >= 1.35;
                final actionButton = SpringButton(
                  builder: (states) => FilledButton(
                    statesController: states,
                    onPressed: actionCallback,
                    child: Text(actionLabel),
                  ),
                );
                final closeButton = dismissCallback == null
                    ? null
                    : SpringButton.icon(
                        builder: (states) => IconButton(
                          statesController: states,
                          tooltip: strings.cancel,
                          onPressed: dismissCallback,
                          color: scheme.onTertiaryContainer,
                          icon: const Icon(Icons.close_rounded),
                        ),
                      );
                final message = Expanded(
                  child: Text(
                    label,
                    style: theme.textTheme.bodyMedium?.copyWith(
                      color: scheme.onTertiaryContainer,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                );
                final progressBar = isDownloading
                    ? Padding(
                        padding: const EdgeInsets.fromLTRB(0, 8, 10, 4),
                        child: ClipRRect(
                          borderRadius: BorderRadius.circular(4),
                          child: LinearProgressIndicator(
                            value: progress,
                            minHeight: 4,
                            color: scheme.primary,
                            backgroundColor: scheme.onTertiaryContainer
                                .withAlpha(48),
                          ),
                        ),
                      )
                    : null;
                if (stackAction) {
                  return Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: <Widget>[
                      Row(
                        children: <Widget>[
                          Icon(icon, color: scheme.onTertiaryContainer),
                          const SizedBox(width: 12),
                          message,
                          if (closeButton != null) ...<Widget>[
                            const SizedBox(width: 4),
                            closeButton,
                          ],
                        ],
                      ),
                      if (progressBar != null) progressBar,
                      Padding(
                        padding: const EdgeInsetsDirectional.only(
                          top: 8,
                          end: 10,
                          bottom: 4,
                        ),
                        child: Align(
                          alignment: AlignmentDirectional.centerEnd,
                          child: actionButton,
                        ),
                      ),
                    ],
                  );
                }
                return Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    Row(
                      children: <Widget>[
                        Icon(icon, color: scheme.onTertiaryContainer),
                        const SizedBox(width: 12),
                        message,
                        const SizedBox(width: 12),
                        actionButton,
                        if (closeButton != null) ...<Widget>[
                          const SizedBox(width: 4),
                          closeButton,
                        ],
                      ],
                    ),
                    if (progressBar != null) progressBar,
                  ],
                );
              },
            ),
          ),
        ),
      ),
    );
  }
}
