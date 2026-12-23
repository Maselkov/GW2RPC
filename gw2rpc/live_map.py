"""
Shares the player's position on the live map of gw2rpc.info, if they turned that on.

- Without that, this module makes no request at all.
- Positions are only sent from open world maps and cities. If the list of these maps is not
  available, nothing is sent.
- The character name is only sent if the player turned that on as well.
- The position is rounded to about 30 metres. The id is random and new each time.
"""
import logging
import secrets
import threading
import time

import requests

log = logging.getLogger()

POSITION_URL = "https://gw2rpc.info/api/live/position"
LEAVE_URL = "https://gw2rpc.info/api/live/leave"
MAPS_URL = "https://gw2rpc.info/data/live-maps.json"

INTERVAL = 10
# After this time, the server has forgotten the player by itself
SERVER_TIMEOUT = 90
STOP_RETRY_DELAY = 3
REQUEST_TIMEOUT = 5
# In continent coordinates. The same as on the server, which never gets to know more
GRID = 48
WVW_REGION = 7


class LiveMapSharer:
    def __init__(self, headers=None, session=None):
        self._session = session or requests.Session()
        self._session.headers.update(headers or {})
        self._allowed_maps = None
        self._id = None
        self._name = None
        self._last_shared = 0
        self._next_share = 0
        self._next_stop = 0
        self._next_maps_request = 0
        self._has_failed = False
        self._thread = None

    @property
    def is_sharing(self):
        """Whether the server may currently know a position"""
        return self._id is not None

    def update(self, status, opted_in):
        """
        Call this regularly. Requests run in the background, one at a time, so that a slow
        server cannot hold up the client.
        """
        if self._thread and self._thread.is_alive():
            return
        if opted_in and status:
            task = lambda: self.share(status, time.time())
        elif not opted_in and self.is_sharing:
            task = lambda: self.stop(time.time())
        else:
            return
        self._thread = threading.Thread(target=task, daemon=True)
        self._thread.start()

    def close(self):
        """Removes the player before the client exits. Waits only briefly"""
        if self._thread:
            self._thread.join(timeout=2)
        if self.is_sharing:
            self._next_stop = 0
            goodbye = threading.Thread(target=lambda: self.stop(time.time()), daemon=True)
            goodbye.start()
            goodbye.join(timeout=2)

    def share(self, status, now):
        """Shares the position if it is time to. Only call this if the player opted in"""
        if self._allowed_maps is None and now >= self._next_maps_request:
            self._next_maps_request = now + INTERVAL
            self._allowed_maps = self._load_allowed_maps()

        if status["map"] not in (self._allowed_maps or ()) or status["region"] == WVW_REGION:
            # Checked every time and not only when it is time to share, so that nobody stays
            # visible after entering WvW, for example
            self.stop(now)
            return

        name = status.get("name")
        if self.is_sharing and name != self._name:
            # Start over with a new id. Otherwise a name would also reveal who the anonymous player
            # was before, or stay visible for a while after it was turned off
            self.stop(now)
            if self.is_sharing:
                return
            self._next_share = now

        if now < self._next_share:
            return

        self._next_share = now + INTERVAL
        self._id = self._id or secrets.token_hex(16)
        self._last_shared = now
        self._name = name
        content = {
            "id": self._id,
            "map": status["map"],
            "x": round(status["x"] / GRID) * GRID,
            "y": round(status["y"] / GRID) * GRID,
            "profession": status["profession"],
            "specialization": status["specialization"],
            "mount": status["mount"],
            "commander": status["commander"],
        }
        if name:
            content["name"] = name
        self._send(POSITION_URL, content)

    def stop(self, now):
        """Removes the player from the map. Does nothing if they are not on it"""
        if not self.is_sharing or now < self._next_stop:
            return
        is_gone = self._send(LEAVE_URL, {"id": self._id})
        # If the server could not be reached, try again until it has forgotten the player anyway
        if is_gone or now - self._last_shared >= SERVER_TIMEOUT:
            self._id = None
        else:
            self._next_stop = now + STOP_RETRY_DELAY

    def _send(self, url, content):
        try:
            self._session.request("POST", url, json=content, timeout=REQUEST_TIMEOUT).raise_for_status()
            self._has_failed = False
            return True
        except requests.RequestException as e:
            self._log_failure("Could not reach the live map", e)
            return False

    def _load_allowed_maps(self):
        try:
            response = self._session.request("GET", MAPS_URL, timeout=REQUEST_TIMEOUT)
            response.raise_for_status()
            return {int(map_id) for map_id in response.json()}
        except (requests.RequestException, ValueError) as e:
            self._log_failure("Could not load the maps of the live map", e)
            return None

    def _log_failure(self, message, error):
        if not self._has_failed:
            log.warning(f"{message}: {error}")
        self._has_failed = True
