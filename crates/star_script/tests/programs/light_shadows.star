// A light's shadows: off at first, chosen by resolution, copied with it.
class Main {
    static func main() {
        const sun = Light("Sun", "directional")
        Debug.print(sun.shadows.to_string() + " " + sun.shadow_resolution.to_string())

        sun.shadow_resolution = 4096
        sun.shadows = true
        Debug.print(sun.shadows.to_string() + " " + sun.shadow_resolution.to_string())

        const twin = sun.copy()
        twin.shadow_resolution = 512
        Debug.print(twin.shadows.to_string() + " " + twin.shadow_resolution.to_string() + " " + sun.shadow_resolution.to_string())

        const lamp = Light("Lamp", "point")
        lamp.shadows = !lamp.shadows
        Debug.print(lamp.shadows.to_string())
    }
}
