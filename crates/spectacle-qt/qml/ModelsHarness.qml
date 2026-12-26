import QtQuick
import QtQuick.Controls as QQC
import org.kde.spectacle.private 1.0

Item {
    id: root
    width: 400
    height: 300
    property int pass: 0
    property int fail: 0

    function check(name, cond, detail) {
        if (cond) { root.pass += 1; console.log("MODELS_TEST PASS " + name) }
        else { root.fail += 1; console.log("MODELS_TEST FAIL " + name + " detail=" + detail) }
    }

    Repeater { id: cmRep; model: CaptureModeModel; delegate: Item { width: 1; height: 1 } }
    Repeater { id: cmTextRep; model: CaptureModeModel; delegate: Text { text: model.display } }
    Repeater { id: rmRep; model: RecordingModeModel; delegate: Item { width: 1; height: 1 } }
    Repeater { id: vfRep; model: VideoFormatModel; delegate: Item { width: 1; height: 1 } }
    InlineMessageList { id: msgList; width: 300; visible: false }
    CaptureModeButtonsColumn { id: modeColumn; visible: false }
    RecordingModeButtonsColumn { id: recColumn; visible: false }

    Component.onCompleted: {
        // ImagePlatform / VideoPlatform fake
        check("image_platform_grab_modes", ImagePlatform.supportedGrabModes === 79,
              ImagePlatform.supportedGrabModes)
        check("image_platform_shutter_modes", ImagePlatform.supportedShutterModes === 3,
              ImagePlatform.supportedShutterModes)
        check("image_shutter_enum", (ImagePlatform.Immediate | ImagePlatform.OnClick) === 3,
              ImagePlatform.Immediate + "+" + ImagePlatform.OnClick)
        check("video_platform_modes", SpectacleCore.videoPlatform.supportedRecordingModes === 7,
              SpectacleCore.videoPlatform.supportedRecordingModes)
        check("video_enum_values",
              VideoPlatform.NoRecordingModes === 0 && VideoPlatform.Screen === 1
              && VideoPlatform.Window === 2 && VideoPlatform.Region === 4
              && VideoPlatform.NoFormat === 0 && VideoPlatform.WebM_VP9 === 1
              && VideoPlatform.MP4_H264 === 2 && VideoPlatform.WebP === 4
              && VideoPlatform.Gif === 8,
              VideoPlatform.NoRecordingModes + "," + VideoPlatform.Screen + "," + VideoPlatform.Window
              + "," + VideoPlatform.Region + " fmt=" + VideoPlatform.NoFormat + "," + VideoPlatform.WebM_VP9
              + "," + VideoPlatform.MP4_H264 + "," + VideoPlatform.WebP + "," + VideoPlatform.Gif)
        check("format_supports_audio",
              SpectacleCore.videoPlatform.formatSupportsAudio(1) === true
              && SpectacleCore.videoPlatform.formatSupportsAudio(2) === true
              && SpectacleCore.videoPlatform.formatSupportsAudio(4) === false
              && SpectacleCore.videoPlatform.formatSupportsAudio(8) === false, "audio")
        check("format_for_path",
              SpectacleCore.videoPlatform.formatForPath("a.webm") === 1
              && SpectacleCore.videoPlatform.formatForPath("a.MP4") === 2
              && SpectacleCore.videoPlatform.formatForPath("a.webp") === 4
              && SpectacleCore.videoPlatform.formatForPath("a.gif") === 8
              && SpectacleCore.videoPlatform.formatForPath("a.png") === 0, "path")

        // VideoFormatModel
        check("video_format_model_count", VideoFormatModel.count === 4 && vfRep.count === 4,
              VideoFormatModel.count + " rep=" + vfRep.count)
        check("video_format_rows",
              VideoFormatModel.formatAt(0) === 1 && VideoFormatModel.displayAt(0) === "WebM/VP9"
              && VideoFormatModel.extensionAt(0) === "webm"
              && VideoFormatModel.formatAt(1) === 2 && VideoFormatModel.displayAt(1) === "MP4/H.264"
              && VideoFormatModel.extensionAt(1) === "mp4"
              && VideoFormatModel.formatAt(2) === 4
              && VideoFormatModel.displayAt(2) === "Animated WebP (better than GIF)"
              && VideoFormatModel.extensionAt(2) === "webp"
              && VideoFormatModel.formatAt(3) === 8
              && VideoFormatModel.displayAt(3) === "GIF (compatible, but inefficient)"
              && VideoFormatModel.extensionAt(3) === "gif",
              VideoFormatModel.displayAt(0) + "|" + VideoFormatModel.displayAt(1) + "|"
              + VideoFormatModel.displayAt(2) + "|" + VideoFormatModel.displayAt(3))
        check("video_format_index_of",
              VideoFormatModel.indexOfFormat(4) === 2
              && VideoFormatModel.indexOfFormat(8) === 3
              && VideoFormatModel.indexOfFormat(0) === -1, "index")
        VideoFormatModel.setFormats(4) // WebP
        check("video_format_set_webp",
              VideoFormatModel.count === 1 && vfRep.count === 1
              && VideoFormatModel.formatAt(0) === 4
              && VideoFormatModel.displayAt(0) === "Animated WebP (better than GIF)"
              && VideoFormatModel.extensionAt(0) === "webp",
              VideoFormatModel.count + " " + VideoFormatModel.displayAt(0) + " " + VideoFormatModel.extensionAt(0))
        VideoFormatModel.setFormats(15)
        check("video_format_restore", VideoFormatModel.count === 4 && vfRep.count === 4,
              VideoFormatModel.count)

        // CaptureModeModel
        check("capture_model_count", CaptureModeModel.count === 5, CaptureModeModel.count)
        check("capture_repeater_count", cmRep.count === 5, cmRep.count)
        check("capture_column_delegates", modeColumn.children.length === 6,
              modeColumn.children.length + " texts=" + modeColumn.children.map(c => c.text).join("|"))
        check("capture_delegate_role_display",
              cmTextRep.count === 5 && cmTextRep.itemAt(0) !== null
              && cmTextRep.itemAt(0).text === "Rectangular Region",
              cmTextRep.itemAt(0) ? cmTextRep.itemAt(0).text : "null")
        check("capture_rows",
              CaptureModeModel.captureModeAt(0) === 0
              && CaptureModeModel.displayAt(0) === "Rectangular Region"
              && CaptureModeModel.captureModeAt(1) === 1
              && CaptureModeModel.displayAt(1) === "All Screens"
              && CaptureModeModel.captureModeAt(2) === 3
              && CaptureModeModel.displayAt(2) === "Current Screen"
              && CaptureModeModel.captureModeAt(3) === 4
              && CaptureModeModel.displayAt(3) === "Active Window"
              && CaptureModeModel.captureModeAt(4) === 5
              && CaptureModeModel.displayAt(4) === "Window Under Cursor"
              && CaptureModeModel.shortcutsAt(0) === "Meta+Shift+Print",
              CaptureModeModel.displayAt(0) + "|" + CaptureModeModel.displayAt(1) + "|"
              + CaptureModeModel.displayAt(2) + "|" + CaptureModeModel.displayAt(3) + "|"
              + CaptureModeModel.displayAt(4) + "|" + CaptureModeModel.shortcutsAt(0))
        check("capture_index_of",
              CaptureModeModel.indexOfCaptureMode(4) === 3
              && CaptureModeModel.indexOfCaptureMode(2) === -1, "index")
        CaptureModeModel.setGrabModes(65) // AllScreens|PerScreenImageNative
        check("capture_set_modes_no_current_screen",
              CaptureModeModel.count === 2 && CaptureModeModel.displayAt(0) === "Rectangular Region"
              && CaptureModeModel.displayAt(1) === "Full Screen" && cmRep.count === 2,
              CaptureModeModel.count + " " + CaptureModeModel.displayAt(0) + "|" + CaptureModeModel.displayAt(1))
        CaptureModeModel.setGrabModes(79)
        check("capture_restore", CaptureModeModel.count === 5 && cmRep.count === 5, CaptureModeModel.count)

        // RecordingModeModel
        check("recording_model_count", RecordingModeModel.count === 3, RecordingModeModel.count)
        check("recording_repeater_count", rmRep.count === 3, rmRep.count)
        check("recording_column_delegates", recColumn.children.length === 4,
              recColumn.children.length + " texts=" + recColumn.children.map(c => c.text).join("|"))
        check("recording_rows",
              RecordingModeModel.recordingModeAt(0) === 4
              && RecordingModeModel.displayAt(0) === "Rectangular Region"
              && RecordingModeModel.recordingModeAt(1) === 1
              && RecordingModeModel.displayAt(1) === "Full Screen"
              && RecordingModeModel.recordingModeAt(2) === 2
              && RecordingModeModel.displayAt(2) === "Window",
              RecordingModeModel.displayAt(0) + "|" + RecordingModeModel.displayAt(1) + "|"
              + RecordingModeModel.displayAt(2))
        check("recording_index_of",
              RecordingModeModel.indexOfRecordingMode(1) === 1
              && RecordingModeModel.indexOfRecordingMode(0) === -1, "index")
        RecordingModeModel.setRecordingModes(0)
        check("recording_set_zero", RecordingModeModel.count === 0 && rmRep.count === 0, RecordingModeModel.count)
        RecordingModeModel.setRecordingModes(3) // Screen|Window
        check("recording_set_screen_window",
              RecordingModeModel.count === 2 && RecordingModeModel.recordingModeAt(0) === 1
              && RecordingModeModel.displayAt(0) === "Full Screen"
              && RecordingModeModel.recordingModeAt(1) === 2
              && RecordingModeModel.displayAt(1) === "Window", RecordingModeModel.count)
        RecordingModeModel.setRecordingModes(7)
        check("recording_restore", RecordingModeModel.count === 3 && rmRep.count === 3, RecordingModeModel.count)

        // Fiação real plataforma -> modelos (equivalente aos connects do C++).
        ImagePlatform.setFakeModes(65, 1) // AllScreens|PerScreenImageNative, Immediate
        check("capture_model_follows_platform_grab_modes",
              CaptureModeModel.count === 2 && CaptureModeModel.displayAt(0) === "Rectangular Region"
              && CaptureModeModel.displayAt(1) === "Full Screen" && cmRep.count === 2
              && ImagePlatform.supportedShutterModes === 1,
              CaptureModeModel.count + " " + CaptureModeModel.displayAt(0) + "|" + CaptureModeModel.displayAt(1))
        ImagePlatform.setFakeModes(79, 3)
        check("capture_model_restored_with_platform",
              CaptureModeModel.count === 5 && cmRep.count === 5
              && ImagePlatform.supportedGrabModes === 79 && ImagePlatform.supportedShutterModes === 3,
              CaptureModeModel.count + " grab=" + ImagePlatform.supportedGrabModes)
        SpectacleCore.videoPlatform.setFakeModes(3, 4) // Screen|Window, WebP
        check("recording_model_follows_platform_modes",
              SpectacleCore.videoPlatform.supportedRecordingModes === 3
              && SpectacleCore.videoPlatform.supportedFormats === 4
              && RecordingModeModel.count === 2 && rmRep.count === 2
              && RecordingModeModel.displayAt(0) === "Full Screen"
              && RecordingModeModel.displayAt(1) === "Window"
              && VideoFormatModel.count === 1 && vfRep.count === 1
              && VideoFormatModel.formatAt(0) === 4
              && VideoFormatModel.displayAt(0) === "Animated WebP (better than GIF)"
              && VideoFormatModel.extensionAt(0) === "webp",
              RecordingModeModel.count + " " + RecordingModeModel.displayAt(0) + "|"
              + RecordingModeModel.displayAt(1) + " rec=" + SpectacleCore.videoPlatform.supportedRecordingModes
              + " fmt=" + SpectacleCore.videoPlatform.supportedFormats
              + " vf=" + VideoFormatModel.count + ":" + VideoFormatModel.displayAt(0))
        SpectacleCore.videoPlatform.setFakeModes(7, 15) // todos os formatos/modos
        check("recording_model_restored_with_platform",
              SpectacleCore.videoPlatform.supportedRecordingModes === 7
              && SpectacleCore.videoPlatform.supportedFormats === 15
              && RecordingModeModel.count === 3 && rmRep.count === 3
              && VideoFormatModel.count === 4 && vfRep.count === 4,
              RecordingModeModel.count + " rec=" + SpectacleCore.videoPlatform.supportedRecordingModes
              + " fmt=" + SpectacleCore.videoPlatform.supportedFormats
              + " vf=" + VideoFormatModel.count)

        // InlineMessageModel
        check("inline_initial_count", InlineMessageModel.count === 0, InlineMessageModel.count)
        check("inline_enums",
              InlineMessageModel.Control.OpenContainingFolder === 1
              && InlineMessageModel.Control.Copy === 2
              && InlineMessageModel.Control.Busy === 4
              && InlineMessageModel.Behavior.Timeout === 1
              && InlineMessageModel.Behavior.Delay === 2,
              typeof InlineMessageModel.Control + " " + typeof InlineMessageModel.Behavior)
        InlineMessageModel.pushMessage("Saved", "file:///tmp/a.png", 1, 2, 2, 0)
        check("inline_push",
              InlineMessageModel.count === 1 && InlineMessageModel.textAt(0) === "Saved"
              && InlineMessageModel.typeAt(0) === 1 && InlineMessageModel.subtypeAt(0) === 2
              && InlineMessageModel.controlsAt(0) === 2 && InlineMessageModel.behaviorsAt(0) === 0
              && String(InlineMessageModel.dataAt(0)) === "file:///tmp/a.png",
              InlineMessageModel.count + " " + InlineMessageModel.textAt(0))
        InlineMessageModel.pushMessage("Saved 2", "file:///tmp/b.png", 1, 2, 0, 0)
        check("inline_replace_subtype",
              InlineMessageModel.count === 1 && InlineMessageModel.textAt(0) === "Saved 2"
              && String(InlineMessageModel.dataAt(0)) === "file:///tmp/b.png",
              InlineMessageModel.count + " " + InlineMessageModel.textAt(0))
        InlineMessageModel.pushMessage("Info A", "", 0, 0, 0, 0)
        InlineMessageModel.pushMessage("Info B", "", 0, 0, 0, 0)
        check("inline_replace_generic_info",
              InlineMessageModel.count === 2 && InlineMessageModel.textAt(1) === "Info B"
              && InlineMessageModel.typeAt(1) === 0, InlineMessageModel.count + " " + InlineMessageModel.textAt(1))
        InlineMessageModel.pushMessage("Warn", "", 3, 0, 0, 0)
        check("inline_append_generic_warning",
              InlineMessageModel.count === 3 && InlineMessageModel.textAt(2) === "Warn"
              && InlineMessageModel.typeAt(2) === 3, InlineMessageModel.count)
        InlineMessageModel.pushMessage("Warn", "", 3, 0, 0, 0)
        check("inline_dedupe_exact", InlineMessageModel.count === 3, InlineMessageModel.count)
        check("inline_list_view_count", msgList.count === 3, msgList.count)
        InlineMessageModel.pop(0)
        check("inline_pop", InlineMessageModel.count === 2 && InlineMessageModel.textAt(0) === "Info B",
              InlineMessageModel.count + " " + InlineMessageModel.textAt(0))
        InlineMessageModel.clear()
        check("inline_clear", InlineMessageModel.count === 0 && msgList.count === 0, InlineMessageModel.count)

        check("time_from_milliseconds",
              SpectacleCore.timeFromMilliseconds(65000) === "01:05"
              && SpectacleCore.timeFromMilliseconds(3665000) === "01:01:05",
              SpectacleCore.timeFromMilliseconds(65000) + " " + SpectacleCore.timeFromMilliseconds(3665000))
        check("core_fake_defaults",
              SpectacleCore.videoMode === false && SpectacleCore.ocrAvailable === false
              && SpectacleCore.ocrStatus === 0 && SpectacleCore.captureTimeRemaining === 0
              && SpectacleCore.captureProgress === 0, "core")

        console.log("MODELS_TEST_RESULT pass=" + root.pass + " fail=" + root.fail)
        Qt.quit()
    }
}
