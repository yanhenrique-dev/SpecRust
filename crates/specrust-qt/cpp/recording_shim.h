#pragma once

#include <QString>
#include <cstddef>
#include <cstdint>

// Recorder real via KPipeWire (opcional: fallback no-op sem KPipeWireRecord).
bool specrust_qt_kpipewire_available();
int specrust_qt_kpipewire_suggested_encoders_mask();
std::size_t specrust_qt_kpipewire_create();
void specrust_qt_kpipewire_destroy(std::size_t handle);
int specrust_qt_kpipewire_state(std::size_t handle);
void specrust_qt_kpipewire_configure(std::size_t handle,
                                      const QString &output,
                                      std::int32_t encoder,
                                      bool system_audio,
                                      bool microphone,
                                      std::int32_t max_pending_frames,
                                      std::uint32_t node_id,
                                      std::uint64_t object_serial);
void specrust_qt_kpipewire_start(std::size_t handle);
void specrust_qt_kpipewire_stop(std::size_t handle);
void specrust_qt_kpipewire_set_max_pending(std::size_t handle, std::int32_t frames);
bool specrust_qt_kpipewire_is_recording_audio(std::size_t handle);

// Ambiente e timer do runtime de gravação (QML).
int specrust_qt_recording_cursor_x();
int specrust_qt_recording_cursor_y();
void specrust_qt_recording_timer_start(std::size_t ownerAddress, std::int32_t interval_ms);
void specrust_qt_recording_timer_stop(std::size_t ownerAddress);

// Notificações recordingStarted / recordingSaveInProgress.
void specrust_qt_recording_notify_started(bool with_audio);
void specrust_qt_recording_notify_save_in_progress();
void specrust_qt_recording_notification_state(std::int32_t state);
int specrust_qt_recording_notification_count();
QString specrust_qt_recording_last_notification_event();
QString specrust_qt_recording_last_notification_title();
QString specrust_qt_recording_last_notification_text();

// Bandeja SNI (KStatusNotifierItem) durante gravação/renderização.
void specrust_qt_recording_tray_update(std::size_t ownerAddress,
                                        std::int32_t state,
                                        bool with_audio,
                                        const QString &subtitle);
bool specrust_qt_recording_tray_active();
QString specrust_qt_recording_tray_title();
QString specrust_qt_recording_tray_subtitle();
QString specrust_qt_recording_tray_icon_mode();
QString specrust_qt_recording_tray_icon_name();
bool specrust_qt_recording_tray_fallback_message();
bool specrust_qt_recording_webp_supported();
void specrust_qt_recording_tray_activate();

// REC-08/10/17/32/38: ambiente da plataforma, minimização de janelas e
// locker de event loop da gravação.
QString specrust_qt_recording_platform_name();
QString specrust_qt_recording_desktop_file();
void specrust_qt_recording_minimize_intersecting(int x, int y, int width, int height);
int specrust_qt_recording_minimized_count();
QString specrust_qt_recording_minimized_names();
void specrust_qt_recording_reset_minimized_log();
void specrust_qt_recording_locker_set(bool active);
bool specrust_qt_recording_locker_active();
