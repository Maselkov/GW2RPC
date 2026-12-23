using System;

namespace Gw2Rpc.BlishHud.Presence;

/// <summary>Tracks since when the player has been on a map or in an encounter.</summary>
public sealed class ActivityTimer {

    private (string Character, int MapId)? _visit;
    private string?                        _encounterId;
    private DateTime                       _visitStart;
    private DateTime                       _encounterStart;

    public DateTime GetStart(string character, int mapId, string? encounterId, DateTime now) {
        if (_visit != (character, mapId)) {
            _visit       = (character, mapId);
            _visitStart  = now;
            _encounterId = null;
        }

        if (_encounterId != encounterId) {
            _encounterId    = encounterId;
            _encounterStart = now;
        }

        return encounterId is null ? _visitStart : _encounterStart;
    }

}
