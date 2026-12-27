#pragma once

#include <QString>
#include <cstddef>
#include <cstdint>

// Recorder real via KPipeWire (opcional: fallback no-op sem KPipeWireRecord).
bool spectacle_qt_kpipewire_available();
int spectacle_qt_kpipewire_suggested_encoders_mask();
std::size_t spectacle_qt_kpipewire_create();
void spectacle_qt_kpipewire_destroy(std::size_t handle);
int spectacle_qt_kpipewire_state(std::size_t handle);
void spectacle_qt_kpipewire_configure(std::size_t handle,
                                      const QString &output,
                                      std::int32_t encoder,
                                      bool system_audio,
                                      bool microphone,
                                      std::int32_t max_pending_frames,
                                      std::uint32_t node_id,
                                      std::uint64_t object_serial);
void spectacle_qt_kpipewire_start(std::size_t handle);
void spectacle_qt_kpipewire_stop(std::size_t handle);
void spectacle_qt_kpipewire_set_max_pending(std::size_t handle, std::int32_t frames);
bool spectacle_qt_kpipewire_is_recording_audio(std::size_t handle);

// Ambiente e timer do runtime de gravação (QML).
QString spectacle_qt_recording_screens_json();
int spectacle_qt_recording_cursor_x();
int spectacle_qt_recording_cursor_y();
void spectacle_qt_recording_timer_start(std::size_t ownerAddress, std::int32_t interval_ms);
void spectacle_qt_recording_timer_stop(std::size_t ownerAddress);

// Notificações recordingStarted / recordingSaveInProgress.
void spectacle_qt_recording_notify_started(bool with_audio);
void spectacle_qt_recording_notify_save_in_progress();
void spectacle_qt_recording_notification_state(std::int32_t state);
int spectacle_qt_recording_notification_count();
QString spectacle_qt_recording_last_notification_event();
QString spectacle_qt_recording_last_notification_title();
QString spectacle_qt_recording_last_notification_text();

// Bandeja SNI (KStatusNotifierItem) durante gravação/renderização.
void spectacle_qt_recording_tray_update(std::size_t ownerAddress,
                                        std::int32_t state,
                                        bool with_audio,
                                        const QString &subtitle);
bool spectacle_qt_recording_tray_active();
QString spectacle_qt_recording_tray_title();
QString spectacle_qt_recording_tray_subtitle();
QString spectacle_qt_recording_tray_icon_mode();
QString spectacle_qt_recording_tray_icon_name();
bool spectacle_qt_recording_tray_fallback_message();
bool spectacle_qt_recording_webp_supported();
void spectacle_qt_recording_tray_activate();

// REC-08/10/17/32/38: ambiente da plataforma, minimização de janelas e
// locker de event loop da gravação.
QString spectacle_qt_recording_platform_name();
QString spectacle_qt_recording_desktop_file();
void spectacle_qt_recording_minimize_intersecting(int x, int y, int width, int height);
int spectacle_qt_recording_minimized_count();
QString spectacle_qt_recording_minimized_names();
void spectacle_qt_recording_reset_minimized_log();
void spectacle_qt_recording_locker_set(bool active);
bool spectacle_qt_recording_locker_active();
