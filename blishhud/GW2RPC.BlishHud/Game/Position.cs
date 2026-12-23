namespace Gw2Rpc.BlishHud.Game;

/// <summary>A position in map space, in metres, as Mumble Link reports it.</summary>
public readonly record struct Position(double East, double North, double Height);

/// <summary>A two-dimensional point. Its unit depends on where it is used.</summary>
public readonly record struct Point(double X, double Y) {

    public double DistanceSquaredTo(Point other) {
        double dx = X - other.X, dy = Y - other.Y;
        return dx * dx + dy * dy;
    }

    public bool IsWithin(double radius, Point center) => DistanceSquaredTo(center) <= radius * radius;

}
