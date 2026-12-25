import QtQuick
import org.kde.spectacle.private 1.0

Item {
    id: root
    property int pass: 0
    property int fail: 0
    function check(name, cond, detail) {
        if (cond) { root.pass += 1; console.log("GEOMETRY_TEST PASS " + name) }
        else { root.fail += 1; console.log("GEOMETRY_TEST FAIL " + name + " detail=" + detail) }
    }
    Component.onCompleted: {
        var r = Qt.rect(10, 20, 100, 50)
        check("rectIntersects_2args", Geometry.rectIntersects(r, Qt.rect(50, 50, 100, 100)) === true)
        check("rectIntersects_2args_false", Geometry.rectIntersects(r, Qt.rect(200, 200, 10, 10)) === false)
        check("rectIntersects_5args", Geometry.rectIntersects(r, 50, 50, 10, 10) === true)
        check("rectIntersects_5args_false", Geometry.rectIntersects(r, 200, 200, 10, 10) === false)
        check("rectContains_2rects", Geometry.rectContains(Qt.rect(0, 0, 100, 100), Qt.rect(10, 10, 20, 20)) === true)
        check("rectContains_2rects_false", Geometry.rectContains(Qt.rect(0, 0, 100, 100), Qt.rect(90, 90, 20, 20)) === false)
        check("rectContains_5args", Geometry.rectContains(Qt.rect(0, 0, 100, 100), 10, 10, 20, 20) === true)
        check("rectContains_3args", Geometry.rectContains(Qt.rect(0, 0, 100, 100), 50, 50) === true)
        check("rectContains_3args_false", Geometry.rectContains(Qt.rect(0, 0, 100, 100), 150, 50) === false)
        var b = Geometry.rectBounded(-50, 10, 40, 20, Qt.rect(0, 0, 200, 100))
        check("rectBounded", b.x === 0 && b.y === 10 && b.width === 40 && b.height === 20,
              b.x + "," + b.y + " " + b.width + "x" + b.height)
        var b2 = Geometry.rectBounded(300, 150, 40, 20, Qt.rect(0, 0, 200, 100))
        check("rectBounded_max", b2.x === 160 && b2.y === 80, b2.x + "," + b2.y)
        var rs = Geometry.rawSize(Qt.size(100.4, 50.6), 2)
        check("rawSize", rs.width === 201 && rs.height === 101, rs.width + "x" + rs.height)
        check("dprRound", Geometry.dprRound(10.26, 2) === 10.5, Geometry.dprRound(10.26, 2))
        check("dprCeil", Geometry.dprCeil(10.1, 2) === 10.5, Geometry.dprCeil(10.1, 2))
        check("dprFloor", Geometry.dprFloor(10.9, 2) === 10.5, Geometry.dprFloor(10.9, 2))
        check("dpx", Geometry.dpx(2) === 0.5, Geometry.dpx(2))
        var mapped = Geometry.mapFromPlatformRect(Qt.rect(10, 20, 100, 50), 2)
        check("mapFromPlatformRect_offscreen", mapped.x === 10 && mapped.y === 20
              && mapped.width === 100 && mapped.height === 50,
              mapped.x + "," + mapped.y + " " + mapped.width + "x" + mapped.height)
        var p = Geometry.mapFromPlatformPoint(Qt.point(10, 20), 2)
        check("mapFromPlatformPoint_offscreen", p.x === 10 && p.y === 20, p.x + "," + p.y)
        check("rectNormalized_rect", Geometry.rectNormalized(Qt.rect(10, 10, -5, -4)).x === 5
              && Geometry.rectNormalized(Qt.rect(10, 10, -5, -4)).width === 5)
        check("rectNormalized_xywh", Geometry.rectNormalized(10, 10, -5, -4).x === 5)
        check("rectClipped", Geometry.rectClipped(Qt.rect(-5, 0, 20, 20), Qt.rect(0, 0, 100, 100)).width === 15)
        check("ellipseContains_rect", Geometry.ellipseContains(Qt.rect(0, 0, 10, 10), 5, 5) === true
              && Geometry.ellipseContains(Qt.rect(0, 0, 10, 10), 20, 5) === false)
        check("ellipseContains_6args", Geometry.ellipseContains(0, 0, 10, 10, 5, 5) === true)
        check("isEmpty_wh", Geometry.isEmpty(0, 5) === true && Geometry.isEmpty(5, 5) === false)
        check("isEmpty_size", Geometry.isEmpty(Qt.size(0, 5)) === true && Geometry.isEmpty(Qt.size(5, 5)) === false)
        check("isEmpty_rect", Geometry.isEmpty(Qt.rect(0, 0, 0, 5)) === true && Geometry.isEmpty(Qt.rect(0, 0, 5, 5)) === false)
        check("isNull_wh", Geometry.isNull(0, 0) === true && Geometry.isNull(0, 1) === false)
        check("isNull_size", Geometry.isNull(Qt.size(0, 0)) === true && Geometry.isNull(Qt.size(1, 0)) === false)
        check("isNull_rect", Geometry.isNull(Qt.rect(0, 0, 0, 0)) === true && Geometry.isNull(Qt.rect(0, 0, 1, 0)) === false)
        check("rectContainsValue_h",
              Geometry.rectContainsValue(Qt.rect(10, 10, 50, 50), 30, 1) === true
              && Geometry.rectContainsValue(Qt.rect(10, 10, 50, 50), 5, 1) === false
              && Geometry.rectContainsValue(Qt.rect(10, 10, 50, 50), 30, 2) === true
              && Geometry.rectContainsValue(Qt.rect(10, 10, 50, 50), 5, 2) === false)
        check("rectContainsValue_both",
              Geometry.rectContainsValue(Qt.rect(10, 10, 50, 50), 30, 3) === true
              && Geometry.rectContainsValue(Qt.rect(10, 10, 50, 50), 5, 3) === false)
        var logical = Geometry.logicalScreensRect()
        check("logicalScreensRect", logical.width > 0 && logical.height > 0 && logical.x === 0 && logical.y === 0,
              logical.x + "," + logical.y + " " + logical.width + "x" + logical.height)
        var unified = Geometry.platformUnifiedRect()
        check("platformUnifiedRect", unified.width > 0 && unified.height > 0 && unified.x === 0 && unified.y === 0,
              unified.x + "," + unified.y + " " + unified.width + "x" + unified.height)

        console.log("GEOMETRY_TEST_RESULT pass=" + root.pass + " fail=" + root.fail)
        Qt.quit()
    }
}
