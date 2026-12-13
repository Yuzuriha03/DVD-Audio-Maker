import 'package:material_ui/material_ui.dart';

import '../localization/app_strings.dart';
import '../services/update_service.dart';
import '../theme/app_theme.dart';
import 'widgets/motion.dart';
import 'widgets/spring_button.dart';

/// Shows the clickable in-app update notice when a system notification could
/// not be posted (notification permission/channel unavailable). It never
/// covers the normal app flow: with no update the child is returned untouched.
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

  Future<void> _download() async {
    final url = service.noticeDownloadUrl;
    if (url == null) {
      return;
    }
    final opened = await service.openDownload(url);
    if (opened) {
      service.dismissInAppNotice();
    }
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: service,
      builder: (context, _) {
        final version = service.noticeVersion;
        final visible = service.inAppNotice && version != null;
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
              : SafeArea(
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
                        child: Row(
                          children: <Widget>[
                            Icon(
                              Icons.system_update_rounded,
                              color: scheme.onTertiaryContainer,
                            ),
                            const SizedBox(width: 12),
                            Expanded(
                              child: Text(
                                strings.updateAvailable(version),
                                style: theme.textTheme.bodyMedium?.copyWith(
                                  color: scheme.onTertiaryContainer,
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                            ),
                            SpringButton(
                              builder: (states) => FilledButton(
                                statesController: states,
                                onPressed: _download,
                                child: Text(strings.updateDownload),
                              ),
                            ),
                            IconButton(
                              tooltip: strings.cancel,
                              onPressed: service.dismissInAppNotice,
                              color: scheme.onTertiaryContainer,
                              icon: const Icon(Icons.close_rounded),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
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
}
