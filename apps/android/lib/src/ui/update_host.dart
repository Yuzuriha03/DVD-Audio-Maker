import 'package:material_ui/material_ui.dart';

import '../localization/app_strings.dart';
import '../services/update_service.dart';
import '../theme/app_theme.dart';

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
        final scheme = Theme.of(context).colorScheme;
        final theme = Theme.of(context);
        return ColoredBox(
          color: scheme.surfaceContainer,
          child: Column(
            children: <Widget>[
              AnimatedSize(
                duration: const Duration(milliseconds: 360),
                curve: SpringCurve.defaultSpatial,
                child: !visible
                    ? const SizedBox(width: double.infinity)
                    : SafeArea(
                        bottom: false,
                        child: Padding(
                          padding: const EdgeInsets.fromLTRB(12, 8, 12, 0),
                          child: Material(
                            color: scheme.tertiaryContainer,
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
                                      style: theme.textTheme.bodyMedium
                                          ?.copyWith(
                                            color: scheme.onTertiaryContainer,
                                            fontWeight: FontWeight.w600,
                                          ),
                                    ),
                                  ),
                                  FilledButton(
                                    onPressed: _download,
                                    child: Text(strings.updateDownload),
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
              ),
              Expanded(
                // The banner already consumed the status bar inset.
                // Same tree shape either way, so the app below keeps its state
                // when the banner appears or goes away.
                child: MediaQuery.removePadding(
                  context: context,
                  removeTop: visible,
                  child: child,
                ),
              ),
            ],
          ),
        );
      },
    );
  }
}
