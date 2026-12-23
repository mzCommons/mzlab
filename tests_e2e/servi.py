"""Static server of the built site for the e2e tests: `python -m http.server`, with a listen queue long enough for the many parallel
connections of a browser (the default of five makes Windows and macOS refuse some of them under load: the scripts of the page fail to load)."""
import sys, functools, socket
from http.server import ThreadingHTTPServer, SimpleHTTPRequestHandler

class Server(ThreadingHTTPServer):
    request_queue_size = 256
    daemon_threads = True

    def handle_error(self, request, client_address):
        # the browser aborts a download when a page closes or navigates (a large .wasm in flight): not an error of the site
        if isinstance(sys.exc_info()[1], ConnectionError): return
        super().handle_error(request, client_address)

class Handler(SimpleHTTPRequestHandler):
    # One connection carries many files, as on a real server. With HTTP/1.0 every file took a connection of its own, and Windows keeps each closed one for
    # two minutes: a page with its offline copy is about 800 files, so a round of tests used up the 16,384 ports and the next files failed
    # with net::ERR_ADDRESS_IN_USE. Without Nagle, or the headers and the body of a small file wait for each other on a connection that stays open.
    protocol_version = "HTTP/1.1"
    disable_nagle_algorithm = True

if __name__ == "__main__":
    port, root = int(sys.argv[1]), sys.argv[2]
    fd = next((int(a[5:]) for a in sys.argv[3:] if a.startswith("--fd=")), None)       # a socket the test already bound and listens on: its port cannot be taken by another test in between
    h = functools.partial(Handler, directory=root)
    if fd is None: Server(("127.0.0.1", port), h).serve_forever()
    else:
        srv = Server(("127.0.0.1", port), h, bind_and_activate=False); srv.socket.close(); srv.socket = socket.socket(fileno=fd); srv.server_activate(); srv.serve_forever()
