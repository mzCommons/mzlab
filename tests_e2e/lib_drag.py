"""The first press of a drag between the groups, for the browser tests."""


def press(pg, x, y):
    """Presses the mouse at `x`, `y` and starts the drag. The first press of a page fetches groups-dnd.js. A real mouse held still goes on sending `dragover`
    and the script joins the drag when it comes; the mouse of a test sends them only while it moves, so the moves wait for the script."""
    pg.mouse.move(x, y); pg.mouse.down()
    pg.wait_for_function("!!window.GDND", timeout=10000)
    pg.mouse.move(x + 4, y + 4); pg.mouse.move(x + 8, y + 8)
