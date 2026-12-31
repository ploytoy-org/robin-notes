"""用已有的模拟器 WDA 会话验证笔记首页导航返回后的菜单。

打开测试工作区的分层列表并回顶。首屏需包含指定行，列表需足够长以折叠大标题。
示例：python3 tools/ios/test_workspace_menu.py --port 8100 R8-Group R8-01.md
"""

import argparse
import json
import time
import urllib.request
import xml.etree.ElementTree as ET


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=8100)
    parser.add_argument("rows", nargs="+", help="首屏测试文件夹或笔记的完整名称")
    args = parser.parse_args()
    server = f"http://127.0.0.1:{args.port}"
    with urllib.request.urlopen(server + "/status", timeout=10) as response:
        status = json.load(response)
    if not status["value"]["ios"].get("simulatorVersion") or not status["sessionId"]:
        raise RuntimeError("请先在 iOS 模拟器中启动 WDA 会话")
    session = server + "/session/" + status["sessionId"]

    def request(path, data=None):
        body = json.dumps(data).encode() if data is not None else None
        with urllib.request.urlopen(session + path, body, timeout=30) as response:
            return json.load(response)["value"]

    def screen():
        time.sleep(0.5)
        return ET.fromstring(request("/source"))

    def find(root, kind, name=None):
        for item in root.iter("XCUIElementType" + kind):
            if item.get("visible") == "true" and (name is None or item.get("name") == name):
                return item
        raise RuntimeError(f"找不到可见的 {kind} {name or ''}")

    def tap(item):
        request("/wda/tap", {
            "x": int(item.get("x")) + int(item.get("width")) // 2,
            "y": int(item.get("y")) + int(item.get("height")) // 2,
        })

    def measure(root):
        bar = find(root, "NavigationBar")
        menu = find(bar, "Button", "notes.workspace-menu")
        return int(bar.get("height")), int(menu.get("width"))

    home = screen()
    app = find(home, "Application")
    x = int(app.get("width")) // 2
    height = int(app.get("height"))
    expanded = measure(home)

    def scroll(start, end):
        request("/actions", {"actions": [{
            "type": "pointer", "id": "finger", "parameters": {"pointerType": "touch"},
            "actions": [
                {"type": "pointerMove", "duration": 0, "x": x, "y": int(height * start)},
                {"type": "pointerDown", "button": 0},
                {"type": "pointerMove", "duration": 400, "x": x, "y": int(height * end)},
                {"type": "pause", "duration": 200},
                {"type": "pointerUp", "button": 0},
            ],
        }]})
        return screen()

    # 图标模式也保留完整辅助功能标签。比较实际宽度，不能只看 label。
    for name in [None, *args.rows]:
        if name:
            tap(find(home, "Cell", name))
            bar = find(screen(), "NavigationBar")
            if bar.get("name") != name:
                raise RuntimeError(f"未进入 {name}")
            # 系统返回项在 iOS 18 使用上页标题，在新版系统使用 BackButton。
            back = find(bar, "Button")
            if back.get("name") not in ("BackButton", find(home, "NavigationBar").get("name")):
                raise RuntimeError("未找到系统返回按钮")
            tap(back)
            home = screen()
        before = measure(home)
        folded = measure(scroll(0.68, 0.41))
        home = scroll(0.29, 0.76)
        after = measure(home)
        print(name or "首次显示", "（栏高，菜单宽）", before, folded, after, flush=True)
        # 大字号时 UIKit 有时会保留小标题。返回时菜单应跟随当时的栏高。
        if (before[0] < expanded[0] - 10) != (before[1] < expanded[1] - 10):
            raise AssertionError("导航返回后菜单与系统标题状态不一致")
        for i, metric in enumerate(("导航栏高度", "菜单宽度")):
            if abs(after[i] - expanded[i]) > 2:
                raise AssertionError(f"回顶后{metric}未恢复到初始值 {expanded[i]}")
            if folded[i] >= expanded[i] - 10:
                raise AssertionError(f"{metric}没有随大标题收起")


if __name__ == "__main__":
    main()
