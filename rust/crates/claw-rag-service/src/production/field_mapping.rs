//! Field mapping framework for enterprise to BeiFeng standard field translation.
//!
//! Supports:
//! - Configuration-based field mapping
//! - Enterprise field names -> BeiFeng standard field names
//! - Reversible mapping (composition support)

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// BeiFeng standard field names
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StandardField {
    // Turbine identifiers
    TurbineId,
    TurbineName,

    // Time series
    Timestamp,
    SamplingInterval,

    // SCADA points
    WindSpeed,
    PowerOutput,
    GearboxOilTemp,
    GeneratorTemp,
    Vibration,
    AlarmCodes,
    RotationSpeed,
    BladePitchAngle,
    YawAngle,

    // Environment
    AmbientTemp,
    Humidity,
    Pressure,
    WindDirection,

    // Status
    OperatingStatus,
    FaultCount,
    MaintenanceStatus,

    // Power quality
    ReactivePower,
    PowerFactor,
    Frequency,

    // Custom/Unknown fields
    Custom(String),
}

impl std::fmt::Display for StandardField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StandardField::TurbineId => write!(f, "turbine_id"),
            StandardField::TurbineName => write!(f, "turbine_name"),
            StandardField::Timestamp => write!(f, "timestamp"),
            StandardField::SamplingInterval => write!(f, "sampling_interval"),
            StandardField::WindSpeed => write!(f, "wind_speed"),
            StandardField::PowerOutput => write!(f, "power_output"),
            StandardField::GearboxOilTemp => write!(f, "gearbox_oil_temp"),
            StandardField::GeneratorTemp => write!(f, "generator_temp"),
            StandardField::Vibration => write!(f, "vibration"),
            StandardField::AlarmCodes => write!(f, "alarm_codes"),
            StandardField::RotationSpeed => write!(f, "rotation_speed"),
            StandardField::BladePitchAngle => write!(f, "blade_pitch_angle"),
            StandardField::YawAngle => write!(f, "yaw_angle"),
            StandardField::AmbientTemp => write!(f, "ambient_temp"),
            StandardField::Humidity => write!(f, "humidity"),
            StandardField::Pressure => write!(f, "pressure"),
            StandardField::WindDirection => write!(f, "wind_direction"),
            StandardField::OperatingStatus => write!(f, "operating_status"),
            StandardField::FaultCount => write!(f, "fault_count"),
            StandardField::MaintenanceStatus => write!(f, "maintenance_status"),
            StandardField::ReactivePower => write!(f, "reactive_power"),
            StandardField::PowerFactor => write!(f, "power_factor"),
            StandardField::Frequency => write!(f, "frequency"),
            StandardField::Custom(name) => write!(f, "custom:{name}"),
        }
    }
}

/// Field mapping entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldMapping {
    /// Enterprise field name
    pub enterprise: String,
    /// BeiFeng standard field name
    pub standard: StandardField,
    /// Optional conversion function type
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversion: Option<FieldConversion>,
    /// Optional description
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Field conversion types
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FieldConversion {
    /// No conversion needed
    None,
    /// Multiply by scale factor
    Scale(f64),
    /// Add offset
    Offset(f64),
    /// Scale and offset: value = (enterprise_value + offset) * scale
    Linear { scale: f64, offset: f64 },
    /// String to enum mapping
    Enum {
        mapping: std::collections::HashMap<String, String>,
    },
    /// Unit conversion (e.g., C to K)
    Unit(UnitConversion),
}

impl FieldConversion {
    /// Apply conversion to a value
    #[must_use]
    pub fn apply(&self, value: f64) -> f64 {
        match self {
            FieldConversion::None => value,
            FieldConversion::Scale(scale) => value * scale,
            FieldConversion::Offset(offset) => value + offset,
            FieldConversion::Linear { scale, offset } => (value + *offset) * *scale,
            FieldConversion::Enum { .. } => value, // Enum requires string input
            FieldConversion::Unit(conv) => conv.apply(value),
        }
    }

    /// Apply conversion to a string value (for enums)
    #[must_use]
    pub fn apply_string(&self, value: &str) -> String {
        match self {
            FieldConversion::Enum { mapping } => mapping
                .get(value)
                .cloned()
                .unwrap_or_else(|| value.to_string()),
            _ => value.to_string(),
        }
    }
}

/// Unit conversion types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitConversion {
    /// Celsius to Kelvin
    CtoK,
    /// Kelvin to Celsius
    KtoC,
    /// Fahrenheit to Celsius
    FtoC,
    /// Meter per second to kilometers per hour
    MsToKmh,
    /// Kilometers per hour to meter per second
    KmhToMs,
    /// Millimeters to meters
    MmToM,
    /// Meters to millimeters
    MToMm,
}

impl UnitConversion {
    /// Apply unit conversion
    #[must_use]
    pub fn apply(&self, value: f64) -> f64 {
        match self {
            UnitConversion::CtoK => value + 273.15,
            UnitConversion::KtoC => value - 273.15,
            UnitConversion::FtoC => (value - 32.0) * 5.0 / 9.0,
            UnitConversion::MsToKmh => value * 3.6,
            UnitConversion::KmhToMs => value / 3.6,
            UnitConversion::MmToM => value / 1000.0,
            UnitConversion::MToMm => value * 1000.0,
        }
    }
}

/// Field mapping configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FieldMappingConfig {
    /// mappings from enterprise to standard fields
    pub mappings: Vec<FieldMapping>,
    /// Default conversion for unmapped fields
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_conversion: Option<FieldConversion>,
}

impl FieldMappingConfig {
    /// Create a new field mapping config
    #[must_use]
    pub fn new() -> Self {
        Self {
            mappings: Vec::new(),
            default_conversion: None,
        }
    }

    /// Create with predefined mappings
    #[must_use]
    pub fn with_mappings(mappings: Vec<FieldMapping>) -> Self {
        Self {
            mappings,
            default_conversion: None,
        }
    }

    /// Add a field mapping
    pub fn add_mapping(&mut self, enterprise: impl Into<String>, standard: StandardField) {
        self.mappings.push(FieldMapping {
            enterprise: enterprise.into(),
            standard,
            conversion: None,
            description: None,
        });
    }

    /// Add a field mapping with conversion
    pub fn add_mapping_with_conversion(
        &mut self,
        enterprise: impl Into<String>,
        standard: StandardField,
        conversion: FieldConversion,
    ) {
        self.mappings.push(FieldMapping {
            enterprise: enterprise.into(),
            standard,
            conversion: Some(conversion),
            description: None,
        });
    }

    /// Add a field mapping with description
    pub fn add_mapping_with_description(
        &mut self,
        enterprise: impl Into<String>,
        standard: StandardField,
        description: impl Into<String>,
    ) {
        self.mappings.push(FieldMapping {
            enterprise: enterprise.into(),
            standard,
            conversion: None,
            description: Some(description.into()),
        });
    }

    /// Look up standard field for enterprise field
    #[must_use]
    pub fn lookup(&self, enterprise: &str) -> Option<&FieldMapping> {
        self.mappings.iter().find(|m| m.enterprise == enterprise)
    }

    /// Map enterprise field to standard field
    #[must_use]
    pub fn map_field(&self, enterprise: &str) -> Option<StandardField> {
        self.lookup(enterprise).map(|m| m.standard.clone())
    }

    /// Get the conversion for a field
    #[must_use]
    pub fn get_conversion(&self, enterprise: &str) -> Option<&FieldConversion> {
        self.lookup(enterprise).and_then(|m| m.conversion.as_ref())
    }

    /// Map a value with conversion
    pub fn map_value(&self, enterprise: &str, value: f64) -> Option<f64> {
        self.get_conversion(enterprise)
            .map(|conv| conv.apply(value))
    }

    /// Map a value with its original enterprise field
    #[must_use]
    pub fn map_value_result(&self, enterprise: &str, value: f64) -> MappedValue {
        match self.lookup(enterprise) {
            Some(m) => {
                let standard = m.standard.clone();
                let mapped_value = m
                    .conversion
                    .as_ref()
                    .map(|conv| conv.apply(value))
                    .unwrap_or(value);
                MappedValue {
                    standard,
                    value: mapped_value,
                    was_mapped: true,
                }
            }
            None => MappedValue {
                standard: StandardField::Custom(enterprise.to_string()),
                value,
                was_mapped: false,
            },
        }
    }

    /// Build a reverse mapping (standard -> enterprise)
    #[must_use]
    pub fn reverse(&self) -> BTreeMap<String, String> {
        self.mappings
            .iter()
            .map(|m| (m.standard.to_string(), m.enterprise.clone()))
            .collect()
    }

    /// Check if a field is mapped
    #[must_use]
    pub fn is_mapped(&self, enterprise: &str) -> bool {
        self.lookup(enterprise).is_some()
    }

    /// Get all enterprise field names
    #[must_use]
    pub fn enterprise_fields(&self) -> Vec<&str> {
        self.mappings
            .iter()
            .map(|m| m.enterprise.as_str())
            .collect()
    }

    /// Get all standard field names
    #[must_use]
    pub fn standard_fields(&self) -> Vec<String> {
        self.mappings
            .iter()
            .map(|m| m.standard.to_string())
            .collect()
    }

    /// Apply mapping to a complete record
    pub fn map_record(
        &self,
        record: &std::collections::HashMap<String, serde_json::Value>,
    ) -> std::collections::HashMap<String, serde_json::Value> {
        let mut mapped = std::collections::HashMap::new();

        for (enterprise_field, value) in record {
            if let Some(m) = self.lookup(enterprise_field) {
                let standard_field = m.standard.to_string();
                let mapped_value = match value {
                    serde_json::Value::Number(n) => {
                        if let Some(conv) = &m.conversion {
                            if let Some(f) = n.as_f64() {
                                let result = conv.apply(f);
                                // Use parse to convert f64 to Number
                                serde_json::Value::Number(
                                    serde_json::Number::from_f64(result).unwrap_or_else(|| {
                                        serde_json::Number::from(
                                            (result * 1_000_000.0).round() as i64 / 1_000_000_i64,
                                        )
                                    }),
                                )
                            } else {
                                value.clone()
                            }
                        } else {
                            value.clone()
                        }
                    }
                    serde_json::Value::String(s) => {
                        if let Some(FieldConversion::Enum { mapping }) = &m.conversion {
                            serde_json::Value::String(
                                mapping.get(s).cloned().unwrap_or_else(|| s.clone()),
                            )
                        } else {
                            value.clone()
                        }
                    }
                    _ => value.clone(),
                };
                mapped.insert(standard_field, mapped_value);
            } else {
                // Keep unmapped fields as-is with custom prefix
                let custom_field = format!("custom:{}", enterprise_field);
                mapped.insert(custom_field, value.clone());
            }
        }

        mapped
    }
}

/// Result of mapping a value
#[derive(Debug, Clone)]
pub struct MappedValue {
    /// The standard field name
    pub standard: StandardField,
    /// The mapped value
    pub value: f64,
    /// Whether the field was actually mapped
    pub was_mapped: bool,
}

impl MappedValue {
    /// Create a new mapped value
    #[must_use]
    pub fn new(standard: StandardField, value: f64, was_mapped: bool) -> Self {
        Self {
            standard,
            value,
            was_mapped,
        }
    }

    /// Get the standard field name
    #[must_use]
    pub fn standard_name(&self) -> String {
        self.standard.to_string()
    }
}

/// Default field mappings for common enterprise systems
pub fn default_cf_mach_mappings() -> FieldMappingConfig {
    let mut config = FieldMappingConfig::new();

    // Turbine identifiers
    config.add_mapping("WT_ID", StandardField::TurbineId);
    config.add_mapping("TurbineName", StandardField::TurbineName);

    // Time series
    config.add_mapping("Timestamp", StandardField::Timestamp);
    config.add_mapping("Interval", StandardField::SamplingInterval);

    // SCADA points
    config.add_mapping_with_conversion(
        "WindSpeed_m/s",
        StandardField::WindSpeed,
        FieldConversion::Unit(UnitConversion::MsToKmh),
    );
    config.add_mapping("PWR", StandardField::PowerOutput);
    config.add_mapping("TEMP_GB", StandardField::GearboxOilTemp);
    config.add_mapping("TEMP_GEN", StandardField::GeneratorTemp);
    config.add_mapping("VIBRATION", StandardField::Vibration);
    config.add_mapping("ALARM_CODES", StandardField::AlarmCodes);

    // Status
    config.add_mapping("OP_STATUS", StandardField::OperatingStatus);
    config.add_mapping("FAULT_CNT", StandardField::FaultCount);

    config
}

/// Default field mappings for CMMS systems
pub fn default_cmms_mappings() -> FieldMappingConfig {
    let mut config = FieldMappingConfig::new();

    config.add_mapping(
        "WorkOrderID",
        StandardField::Custom("work_order_id".to_string()),
    );
    config.add_mapping("TurbineID", StandardField::TurbineId);
    config.add_mapping("Component", StandardField::Custom("component".to_string()));
    config.add_mapping("Status", StandardField::Custom("status".to_string()));
    config.add_mapping("OpenedAt", StandardField::Custom("opened_at".to_string()));
    config.add_mapping(
        "Description",
        StandardField::Custom("description".to_string()),
    );

    config
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_mapping_lookup() {
        let config = default_cf_mach_mappings();

        assert!(config.is_mapped("WT_ID"));
        assert_eq!(config.map_field("WT_ID"), Some(StandardField::TurbineId));

        assert!(!config.is_mapped("nonexistent_field"));
        assert_eq!(config.map_field("nonexistent_field"), None);
    }

    #[test]
    fn field_conversion_scale() {
        let conv = FieldConversion::Scale(2.0);
        assert_eq!(conv.apply(10.0), 20.0);
    }

    #[test]
    fn field_conversion_offset() {
        let conv = FieldConversion::Offset(100.0);
        assert_eq!(conv.apply(50.0), 150.0);
    }

    #[test]
    fn field_conversion_linear() {
        let conv = FieldConversion::Linear {
            scale: 1.5,
            offset: 10.0,
        };
        assert!((conv.apply(100.0) - 165.0).abs() < 0.001);
    }

    #[test]
    fn unit_conversion_ctok() {
        let conv = UnitConversion::CtoK;
        assert_eq!(conv.apply(0.0), 273.15);
    }

    #[test]
    fn unit_conversion_ms_to_kmh() {
        let conv = UnitConversion::MsToKmh;
        assert_eq!(conv.apply(10.0), 36.0);
    }

    #[test]
    fn map_record() {
        let config = default_cf_mach_mappings();

        let mut record = std::collections::HashMap::new();
        record.insert(
            "WT_ID".to_string(),
            serde_json::Value::String("T-001".to_string()),
        );
        // Use parse to create Number from f64
        record.insert(
            "WindSpeed_m/s".to_string(),
            serde_json::Value::Number(serde_json::Number::from_f64(10.0).unwrap()),
        );
        record.insert(
            "PWR".to_string(),
            serde_json::Value::Number(serde_json::Number::from_f64(1000.0).unwrap()),
        );

        let mapped = config.map_record(&record);

        assert!(mapped.contains_key("turbine_id"));
        assert!(mapped.contains_key("wind_speed"));
        assert!(mapped.contains_key("power_output"));
        assert!(!mapped.contains_key("WT_ID"));
    }

    #[test]
    fn reverse_mapping() {
        let config = default_cf_mach_mappings();
        let reverse = config.reverse();

        assert_eq!(reverse.get("turbine_id"), Some(&"WT_ID".to_string()));
        assert_eq!(reverse.get("power_output"), Some(&"PWR".to_string()));
    }

    #[test]
    fn unmapped_fields_get_custom_prefix() {
        let config = default_cf_mach_mappings();

        let mut record = std::collections::HashMap::new();
        record.insert(
            "CustomField".to_string(),
            serde_json::Value::String("value".to_string()),
        );

        let mapped = config.map_record(&record);

        assert!(mapped.contains_key("custom:CustomField"));
    }
}
