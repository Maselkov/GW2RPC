using System;
using System.Collections.Generic;

namespace Gw2Rpc.BlishHud.Presence;

public sealed record AnnouncerOptions(bool Enabled, bool EnabledInWvw, IReadOnlyList<Uri> Webhooks);
