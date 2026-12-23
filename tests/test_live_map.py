"""
Privacy rules of the live map. Run with: python3 -m unittest discover tests
Nothing here talks to the real server.
"""
import importlib.util
import json
import pathlib
import unittest

import requests

# Loaded directly, because the package itself needs Windows
path = pathlib.Path(__file__).parent.parent / "gw2rpc" / "live_map.py"
spec = importlib.util.spec_from_file_location("live_map", path)
live_map = importlib.util.module_from_spec(spec)
spec.loader.exec_module(live_map)

QUEENSDALE = {"map": 15, "region": 4, "x": 44010.7, "y": 29003.2, "profession": 1,
              "specialization": 27, "mount": 5, "commander": True}


class FakeSession:
    def __init__(self):
        self.headers = {}
        self.requests = []
        self.status = {"GET": 200, "POST": 204, "LEAVE": 204}

    def request(self, method, url, json=None, timeout=None):
        if url.endswith("/leave"):
            method = "LEAVE"
        self.requests.append((method, json))
        response = requests.Response()
        response.status_code = self.status[method]
        response._content = b'{"15": {"name": "Queensdale"}}'
        return response

    def methods(self):
        return [method for method, _ in self.requests]


class LiveMapTest(unittest.TestCase):
    def setUp(self):
        self.session = FakeSession()
        self.sharer = live_map.LiveMapSharer(session=self.session)

    def update(self, status, opted_in):
        self.sharer.update(status, opted_in)
        if self.sharer._thread:
            self.sharer._thread.join()

    def test_sends_nothing_without_opt_in(self):
        for _ in range(100):
            self.update(QUEENSDALE, False)
            self.update(None, False)
        self.sharer.close()
        self.assertEqual(self.session.requests, [])

    def test_sends_only_what_the_player_was_told(self):
        self.update(QUEENSDALE, True)
        sent = self.session.requests[1][1]
        self.assertEqual(set(sent), {"id", "map", "x", "y", "profession", "specialization", "mount", "commander"})
        self.assertRegex(sent["id"], "^[0-9a-f]{32}$")
        self.assertEqual((sent["x"], sent["y"]), (44016, 28992))
        json.dumps(sent)

    def test_sends_the_name_only_if_that_was_turned_on_too(self):
        named = {**QUEENSDALE, "name": "Logan Thackeray"}
        self.sharer.share({**QUEENSDALE, "name": None}, 1000)
        self.sharer.share(named, 1001)
        self.sharer.share(QUEENSDALE, 1002)
        sent = [body for method, body in self.session.requests if method == "POST"]
        self.assertEqual([body.get("name") for body in sent], [None, "Logan Thackeray", None])
        self.assertEqual(len({body["id"] for body in sent}), 3)
        self.assertEqual(self.session.methods(), ["GET", "POST", "LEAVE", "POST", "LEAVE", "POST"])

    def test_sends_every_ten_seconds(self):
        for second in range(60):
            self.sharer.share(QUEENSDALE, 1000 + second)
        self.assertEqual(self.session.methods().count("POST"), 6)

    def test_opting_out_removes_the_player_at_once_and_for_good(self):
        self.update(QUEENSDALE, True)
        for _ in range(50):
            self.update(QUEENSDALE, False)
        self.assertEqual(self.session.methods(), ["GET", "POST", "LEAVE"])

    def test_entering_wvw_removes_the_player_at_once(self):
        self.sharer.share(QUEENSDALE, 1000)
        for second in range(1, 60):
            self.sharer.share({**QUEENSDALE, "map": 38, "region": 7}, 1000 + second)
        self.assertEqual(self.session.methods(), ["GET", "POST", "LEAVE"])

    def test_never_shares_from_other_maps(self):
        for map_id, region in ((38, 7), (15, 7), (1062, 10), (350, 2), (1215, 12)):
            for second in range(60):
                self.sharer.share({**QUEENSDALE, "map": map_id, "region": region}, 1000 + second)
        self.assertNotIn("POST", self.session.methods())

    def test_shares_nothing_if_the_list_of_maps_is_missing(self):
        self.session.status["GET"] = 500
        for second in range(60):
            self.sharer.share(QUEENSDALE, 1000 + second)
        self.assertEqual(self.session.methods(), ["GET"] * 6)

    def test_cannot_be_recognized_after_returning(self):
        self.sharer.share(QUEENSDALE, 1000)
        self.sharer.stop(1005)
        self.sharer.share(QUEENSDALE, 1020)
        ids = {body["id"] for method, body in self.session.requests if method == "POST"}
        self.assertEqual(len(ids), 2)

    def test_keeps_trying_to_leave(self):
        self.sharer.share(QUEENSDALE, 1000)
        self.session.status["LEAVE"] = 502
        for second in range(1, 10):
            self.sharer.stop(1000 + second)
        self.assertTrue(self.sharer.is_sharing)
        self.assertEqual(self.session.methods().count("LEAVE"), 3)
        self.session.status["LEAVE"] = 204
        self.sharer.stop(1010)
        self.assertFalse(self.sharer.is_sharing)

    def test_leaves_when_the_client_exits(self):
        self.update(QUEENSDALE, True)
        self.sharer.close()
        self.assertEqual(self.session.methods()[-1], "LEAVE")


if __name__ == "__main__":
    unittest.main()
