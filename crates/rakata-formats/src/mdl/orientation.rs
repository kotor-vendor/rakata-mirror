//! Quaternion and axis-angle conversion utilities for MDL orientation data.
//!
//! Binary MDL stores orientations as quaternions `[w, x, y, z]`.
//! ASCII MDL uses axis-angle representation `x y z angle` (angle in radians).
//! These functions convert between the two representations.

/// Converts a quaternion `[w, x, y, z]` to axis-angle `[ax, ay, az, angle]`.
///
/// The angle is in radians. Identity quaternion `[1, 0, 0, 0]` produces
/// `[0, 0, 0, 0]` (zero rotation).
#[must_use]
pub fn quat_to_axis_angle(q: [f32; 4]) -> [f32; 4] {
    let [w, x, y, z] = q;

    // Normalize the quaternion to handle slight denormalization from f32 math.
    let len = (w * w + x * x + y * y + z * z).sqrt();
    if len < f32::EPSILON {
        return [0.0, 0.0, 0.0, 0.0];
    }
    let w = w / len;
    let x = x / len;
    let y = y / len;
    let z = z / len;

    // Ensure w is in [-1, 1] for acos (clamp for floating-point safety).
    let w_clamped = w.clamp(-1.0, 1.0);
    let angle = 2.0 * w_clamped.acos();

    let sin_half = (1.0 - w_clamped * w_clamped).sqrt();

    if sin_half < 1.0e-6 {
        // Near-zero rotation -- axis is arbitrary, return zero vector.
        [0.0, 0.0, 0.0, 0.0]
    } else {
        [x / sin_half, y / sin_half, z / sin_half, angle]
    }
}

/// Converts axis-angle `[ax, ay, az, angle]` to quaternion `[w, x, y, z]`.
///
/// The angle is in radians. A zero-length axis or zero angle produces the
/// identity quaternion `[1, 0, 0, 0]`.
#[must_use]
pub fn axis_angle_to_quat(aa: [f32; 4]) -> [f32; 4] {
    let [ax, ay, az, angle] = aa;

    let axis_len = (ax * ax + ay * ay + az * az).sqrt();
    if axis_len < 1.0e-6 || angle.abs() < 1.0e-6 {
        return [1.0, 0.0, 0.0, 0.0];
    }

    // Normalize the axis.
    let nx = ax / axis_len;
    let ny = ay / axis_len;
    let nz = az / axis_len;

    let half = angle * 0.5;
    let sin_half = half.sin();
    let cos_half = half.cos();

    [cos_half, nx * sin_half, ny * sin_half, nz * sin_half]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(a: [f32; 4], b: [f32; 4], eps: f32) -> bool {
        a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < eps)
    }

    #[test]
    fn identity_quaternion() {
        let aa = quat_to_axis_angle([1.0, 0.0, 0.0, 0.0]);
        assert_eq!(aa, [0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn identity_axis_angle() {
        let q = axis_angle_to_quat([0.0, 0.0, 0.0, 0.0]);
        assert_eq!(q, [1.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn rotation_90_deg_around_z() {
        let angle = std::f32::consts::FRAC_PI_2; // 90 degrees
        let q = axis_angle_to_quat([0.0, 0.0, 1.0, angle]);

        let half = angle * 0.5;
        let expected = [half.cos(), 0.0, 0.0, half.sin()];
        assert!(approx_eq(q, expected, 1.0e-6));

        // Roundtrip
        let aa = quat_to_axis_angle(q);
        assert!(
            (aa[3] - angle).abs() < 1.0e-5,
            "angle mismatch: {} vs {}",
            aa[3],
            angle
        );
        assert!(
            (aa[2] - 1.0).abs() < 1.0e-5,
            "axis Z should be 1.0: {}",
            aa[2]
        );
    }

    #[test]
    fn rotation_180_deg_around_x() {
        let angle = std::f32::consts::PI;
        let q = axis_angle_to_quat([1.0, 0.0, 0.0, angle]);

        let aa = quat_to_axis_angle(q);
        assert!(
            (aa[3] - angle).abs() < 1.0e-4,
            "angle: {} vs {}",
            aa[3],
            angle
        );
        assert!((aa[0] - 1.0).abs() < 1.0e-4, "axis X: {}", aa[0]);
    }

    #[test]
    fn roundtrip_arbitrary_rotation() {
        let original = [0.5, 0.5, 0.5, 0.5]; // 120 deg around [1,1,1]
        let aa = quat_to_axis_angle(original);
        let recovered = axis_angle_to_quat(aa);

        // Quaternions q and -q represent the same rotation.
        let same = approx_eq(original, recovered, 1.0e-5);
        let negated = approx_eq(
            original,
            [-recovered[0], -recovered[1], -recovered[2], -recovered[3]],
            1.0e-5,
        );
        assert!(
            same || negated,
            "roundtrip failed: {original:?} -> {aa:?} -> {recovered:?}"
        );
    }

    #[test]
    fn near_zero_rotation() {
        // Very small rotation -- should not produce NaN.
        let q = [0.9999999, 0.0000001, 0.0, 0.0];
        let aa = quat_to_axis_angle(q);
        assert!(aa.iter().all(|v| v.is_finite()), "NaN in result: {aa:?}");
    }

    #[test]
    fn unnormalized_quaternion() {
        // Scale of [0.5, 0.5, 0.5, 0.5] * 2
        let q = [1.0, 1.0, 1.0, 1.0];
        let aa = quat_to_axis_angle(q);
        assert!(aa.iter().all(|v| v.is_finite()), "NaN in result: {aa:?}");

        // Should produce same result as normalized version.
        let aa_norm = quat_to_axis_angle([0.5, 0.5, 0.5, 0.5]);
        assert!(approx_eq(aa, aa_norm, 1.0e-5));
    }
}
