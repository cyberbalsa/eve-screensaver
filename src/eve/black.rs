use anyhow::{Result, bail};
use std::collections::HashMap;

/// Value decoded from an EVE Online `.black` (Trinity binary object) file.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum BlackValue {
    Str(String),
    Bool(bool),
    Int(i32),
    Float(f32),
    Vec3([f32; 3]),
    Vec4([f32; 4]),
    Mat4([[f32; 4]; 4]),
    Obj(BlackObject),
    Array(Vec<BlackValue>),
    Instances(Vec<[f32; 11]>),
    IndexBuffer(Vec<u32>),
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct BlackObject {
    pub id: u32,
    pub type_name: String,
    pub fields: HashMap<String, BlackValue>,
}

impl BlackObject {
    pub fn get_str(&self, key: &str) -> &str {
        match self.fields.get(key) {
            Some(BlackValue::Str(s)) => s.as_str(),
            _ => "",
        }
    }

    pub fn get_i32(&self, key: &str, default: i32) -> i32 {
        match self.fields.get(key) {
            Some(BlackValue::Int(v)) => *v,
            _ => default,
        }
    }

    pub fn get_f32(&self, key: &str, default: f32) -> f32 {
        match self.fields.get(key) {
            Some(BlackValue::Float(v)) => *v,
            Some(BlackValue::Int(v)) => *v as f32,
            _ => default,
        }
    }

    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        match self.fields.get(key) {
            Some(BlackValue::Bool(v)) => *v,
            _ => default,
        }
    }

    pub fn get_vec3(&self, key: &str) -> Option<[f32; 3]> {
        match self.fields.get(key) {
            Some(BlackValue::Vec3(v)) => Some(*v),
            Some(BlackValue::Vec4(v)) => Some([v[0], v[1], v[2]]),
            _ => None,
        }
    }

    pub fn get_vec4(&self, key: &str) -> Option<[f32; 4]> {
        match self.fields.get(key) {
            Some(BlackValue::Vec4(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn get_mat4(&self, key: &str) -> Option<[[f32; 4]; 4]> {
        match self.fields.get(key) {
            Some(BlackValue::Mat4(m)) => Some(*m),
            _ => None,
        }
    }

    pub fn get_obj(&self, key: &str) -> Option<&BlackObject> {
        match self.fields.get(key) {
            Some(BlackValue::Obj(o)) => Some(o),
            _ => None,
        }
    }

    pub fn get_obj_array(&self, key: &str) -> Vec<&BlackObject> {
        match self.fields.get(key) {
            Some(BlackValue::Array(arr)) => arr
                .iter()
                .filter_map(|v| match v {
                    BlackValue::Obj(o) => Some(o),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    pub fn get_instances(&self, key: &str) -> &[[f32; 11]] {
        match self.fields.get(key) {
            Some(BlackValue::Instances(v)) => v.as_slice(),
            _ => &[],
        }
    }

    pub fn get_indices(&self, key: &str) -> &[u32] {
        match self.fields.get(key) {
            Some(BlackValue::IndexBuffer(v)) => v.as_slice(),
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
enum FieldKind {
    Str,
    Bool,
    I32,
    F32,
    Vec2,
    Vec3,
    Vec4,
    Mat4,
    Obj,
    ObjArray,
    InstanceArray,
    IndexArray,
    StridedBlob,
    ConstParamArray,
}

fn lookup_field(type_name: &str, field: &str) -> Option<FieldKind> {
    use FieldKind::*;
    Some(match (type_name, field) {
        // EveSOFDataMaterial & EveSOFDataParameter & EveSOFDataTexture
        ("EveSOFDataMaterial", "name") => Str,
        ("EveSOFDataMaterial", "parameters") => ObjArray,
        ("EveSOFDataParameter", "name") => Str,
        ("EveSOFDataParameter", "value") => Vec4,
        ("EveSOFDataTexture", "name" | "resFilePath") => Str,

        // EveSOFDataFaction & children
        ("EveSOFDataFaction", "name" | "description" | "resPathInsert") => Str,
        (
            "EveSOFDataFaction",
            "materialUsageMtl1" | "materialUsageMtl2" | "materialUsageMtl3" | "materialUsageMtl4",
        ) => I32,
        ("EveSOFDataFaction", "areaTypes" | "colorSet" | "logoSet" | "visibilityGroupSet") => Obj,
        (
            "EveSOFDataFaction",
            "children" | "planeSets" | "spotlightSets" | "decals" | "materialSets",
        ) => ObjArray,
        ("EveSOFDataArea", _) => Obj,
        ("EveSOFDataAreaMaterial", "colorType") => I32,
        ("EveSOFDataAreaMaterial", "material1" | "material2" | "material3" | "material4") => Str,
        ("EveSOFDataFactionColorSet", _) => Vec4,
        ("EveSOFDataFactionChild", "name") => Str,
        ("EveSOFDataFactionChild", "groupIndex") => I32,
        ("EveSOFDataFactionChild", "isVisible") => Bool,
        ("EveSOFDataFactionPlaneSet", "name") => Str,
        ("EveSOFDataFactionPlaneSet", "groupIndex") => I32,
        ("EveSOFDataFactionPlaneSet", "color") => Vec4,
        ("EveSOFDataFactionSpotlightSet", "name") => Str,
        ("EveSOFDataFactionSpotlightSet", "groupIndex") => I32,
        ("EveSOFDataFactionSpotlightSet", "coneColor" | "flareColor" | "spriteColor") => Vec4,
        ("EveSOFDataFactionVisibilityGroupSet", "visibilityGroups") => ObjArray,
        ("EveSOFDataGenericString", "str") => Str,
        ("EveSOFDataLogoSet", _) => Obj,
        ("EveSOFDataLogo", "textures") => ObjArray,

        // EveSOFDataHull
        ("EveSOFDataHull", "name" | "description" | "category" | "geometryResFilePath") => Str,
        ("EveSOFDataHull", "sof6" | "isSkinned" | "enableDynamicBoundingSphere" | "castShadow") => {
            Bool
        }
        ("EveSOFDataHull", "buildClass" | "impactEffectType") => I32,
        ("EveSOFDataHull", "audioPosition" | "shapeEllipsoidCenter" | "shapeEllipsoidRadius") => {
            Vec3
        }
        ("EveSOFDataHull", "boundingSphere") => Vec4,
        ("EveSOFDataHull", "booster") => Obj,
        (
            "EveSOFDataHull",
            "opaqueAreas"
            | "decalAreas"
            | "transparentAreas"
            | "additiveAreas"
            | "depthAreas"
            | "distortionAreas"
            | "instancedMeshes"
            | "spriteSets"
            | "spriteLineSets"
            | "spotlightSets"
            | "lightSets"
            | "planeSets"
            | "hazeSets"
            | "banners"
            | "bannerSets"
            | "children"
            | "childSets"
            | "controllers"
            | "decalSets"
            | "locatorSets"
            | "locatorTurrets"
            | "soundEmitters"
            | "animations",
        ) => ObjArray,

        // EveSOFDataHullArea
        ("EveSOFDataHullArea", "name" | "shader") => Str,
        ("EveSOFDataHullArea", "areaType" | "blockedMaterials" | "index" | "count") => I32,
        ("EveSOFDataHullArea", "parameters" | "textures") => ObjArray,

        // EveSOFDataInstancedMesh
        ("EveSOFDataInstancedMesh", "name" | "shader" | "geometryResPath") => Str,
        ("EveSOFDataInstancedMesh", "lowestLodVisible" | "displayModifier") => I32,
        ("EveSOFDataInstancedMesh", "textures" | "parameters") => ObjArray,
        ("EveSOFDataInstancedMesh", "instances") => InstanceArray,

        // Booster
        ("EveSOFDataHullBooster", "alwaysOn") => Bool,
        ("EveSOFDataHullBooster", "items") => ObjArray,
        ("EveSOFDataHullBoosterItem", "transform") => Mat4,
        ("EveSOFDataHullBoosterItem", "atlasIndex0" | "atlasIndex1" | "functionality") => I32,
        ("EveSOFDataHullBoosterItem", "hasTrails") => Bool,

        // SpriteSet
        ("EveSOFDataHullSpriteSet", "name" | "visibilityGroup") => Str,
        ("EveSOFDataHullSpriteSet", "skinned") => Bool,
        ("EveSOFDataHullSpriteSet", "items") => ObjArray,
        ("EveSOFDataHullSpriteSetItem", "name") => Str,
        ("EveSOFDataHullSpriteSetItem", "boneIndex" | "colorType" | "groupIndex") => I32,
        (
            "EveSOFDataHullSpriteSetItem",
            "blinkPhase" | "blinkRate" | "falloff" | "intensity" | "maxScale" | "minScale" | "saturation",
        ) => F32,
        ("EveSOFDataHullSpriteSetItem", "position") => Vec3,
        ("EveSOFDataHullSpriteSetItem", "light") => Obj,

        // SpriteLineSet
        ("EveSOFDataHullSpriteLineSet", "name" | "visibilityGroup") => Str,
        ("EveSOFDataHullSpriteLineSet", "skinned") => Bool,
        ("EveSOFDataHullSpriteLineSet", "items") => ObjArray,
        ("EveSOFDataHullSpriteLineSetItem", "name") => Str,
        ("EveSOFDataHullSpriteLineSetItem", "boneIndex" | "colorType" | "groupIndex") => I32,
        ("EveSOFDataHullSpriteLineSetItem", "isCircle") => Bool,
        (
            "EveSOFDataHullSpriteLineSetItem",
            "blinkPhase"
            | "blinkPhaseShift"
            | "blinkRate"
            | "falloff"
            | "intensity"
            | "maxScale"
            | "minScale"
            | "saturation"
            | "spacing",
        ) => F32,
        ("EveSOFDataHullSpriteLineSetItem", "position" | "scaling") => Vec3,
        ("EveSOFDataHullSpriteLineSetItem", "rotation") => Vec4,
        ("EveSOFDataHullSpriteLineSetItem", "light") => Obj,

        // SpotlightSet
        (
            "EveSOFDataHullSpotlightSet",
            "name" | "coneTextureResPath" | "glowTextureResPath" | "visibilityGroup",
        ) => Str,
        ("EveSOFDataHullSpotlightSet", "skinned") => Bool,
        ("EveSOFDataHullSpotlightSet", "zOffset") => F32,
        ("EveSOFDataHullSpotlightSet", "items") => ObjArray,
        ("EveSOFDataHullSpotlightSetItem", "name") => Str,
        ("EveSOFDataHullSpotlightSetItem", "boneIndex" | "colorType" | "groupIndex") => I32,
        ("EveSOFDataHullSpotlightSetItem", "boosterGainInfluence") => Bool,
        (
            "EveSOFDataHullSpotlightSetItem",
            "coneIntensity" | "flareIntensity" | "spriteIntensity" | "saturation",
        ) => F32,
        ("EveSOFDataHullSpotlightSetItem", "spriteScale") => Vec3,
        ("EveSOFDataHullSpotlightSetItem", "transform") => Mat4,
        ("EveSOFDataHullSpotlightSetItem", "light") => Obj,

        // LightSet
        ("EveSOFDataHullLightSet", "name" | "visibilityGroup") => Str,
        ("EveSOFDataHullLightSet", "items") => ObjArray,
        ("EveSOFDataHullLightSetItem", "name") => Str,
        ("EveSOFDataHullLightSetItem", "lightColor" | "boneIndex" | "groupIndex") => I32,
        ("EveSOFDataHullLightSetItem", "brightness" | "innerRadius" | "radius" | "noiseAmplitude") => F32,
        ("EveSOFDataHullLightSetItem", "position") => Vec3,
        ("EveSOFDataHullLightSetTexturedPointLight", "name" | "texturePath") => Str,
        (
            "EveSOFDataHullLightSetTexturedPointLight",
            "brightness" | "innerRadius" | "noiseOctaves" | "radius",
        ) => F32,
        ("EveSOFDataHullLightSetTexturedPointLight", "position") => Vec3,

        // PlaneSet
        (
            "EveSOFDataHullPlaneSet",
            "name" | "layer1MapResPath" | "layer2MapResPath" | "maskMapResPath" | "visibilityGroup",
        ) => Str,
        ("EveSOFDataHullPlaneSet", "atlasSize" | "usage") => I32,
        ("EveSOFDataHullPlaneSet", "atlasAspectRatio") => Vec2,
        ("EveSOFDataHullPlaneSet", "skinned") => Bool,
        ("EveSOFDataHullPlaneSet", "items") => ObjArray,
        ("EveSOFDataHullPlaneSetItem", "name") => Str,
        (
            "EveSOFDataHullPlaneSetItem",
            "blinkMode" | "boneIndex" | "colorType" | "groupIndex" | "maskMapAtlasIndex",
        ) => I32,
        (
            "EveSOFDataHullPlaneSetItem",
            "blinkPhase" | "blinkRate" | "intensity" | "saturation" | "rate" | "phase" | "dutyCycle",
        ) => F32,
        ("EveSOFDataHullPlaneSetItem", "position" | "scaling") => Vec3,
        (
            "EveSOFDataHullPlaneSetItem",
            "color"
            | "rotation"
            | "layer1Scroll"
            | "layer1Transform"
            | "layer2Scroll"
            | "layer2Transform",
        ) => Vec4,
        ("EveSOFDataHullPlaneSetItem", "lights") => ObjArray,

        // Remaining hull helper objects (parsed cleanly so offsets never desync!)
        ("EveSOFDataHullBanner", "name" | "visibilityGroup") => Str,
        ("EveSOFDataHullBanner", "usage" | "boneIndex" | "bone") => I32,
        ("EveSOFDataHullBanner", "angleX" | "angleY") => F32,
        ("EveSOFDataHullBanner", "position" | "scaling") => Vec3,
        ("EveSOFDataHullBanner", "rotation") => Vec4,
        ("EveSOFDataHullBanner", "lightOverride" | "light") => Obj,
        ("EveSOFDataHullBannerSet", "name" | "visibilityGroup") => Str,
        ("EveSOFDataHullBannerSet", "banners" | "items") => ObjArray,
        ("EveSOFDataHullBannerSetItem", "name" | "visibilityGroup") => Str,
        ("EveSOFDataHullBannerSetItem", "usage" | "boneIndex" | "bone") => I32,
        ("EveSOFDataHullBannerSetItem", "angleX" | "angleY") => F32,
        ("EveSOFDataHullBannerSetItem", "position" | "scaling") => Vec3,
        ("EveSOFDataHullBannerSetItem", "rotation") => Vec4,
        ("EveSOFDataHullBannerSetItem", "light" | "lightOverride") => Obj,
        ("EveSOFDataHullChild", "redFilePath" | "name" | "visibilityGroup") => Str,
        ("EveSOFDataHullChild", "groupIndex") => I32,
        ("EveSOFDataHullChild", "translation" | "scaling") => Vec3,
        ("EveSOFDataHullChild", "rotation") => Vec4,
        ("EveSOFDataHullChild", "isVisible") => Bool,

        // EVE Runtime Child FX scene graph (used by jita_fx_01a.black, station/ship child .black files!)
        ("EveChildContainer", "name" | "customName") => Str,
        (
            "EveChildContainer",
            "display" | "alwaysOn" | "updateOnDisplay" | "useSRT" | "staticTransform"
            | "useStaticRotation" | "useStaticScale",
        ) => Bool,
        ("EveChildContainer", "displayFilter" | "reflectionMode") => I32,
        ("EveChildContainer", "translation" | "scaling") => Vec3,
        ("EveChildContainer", "rotation") => Vec4,
        ("EveChildContainer", "localTransform") => Mat4,
        ("EveChildContainer", "inheritProperties") => Obj,
        (
            "EveChildContainer",
            "objects" | "lights" | "transformModifiers" | "curveSets" | "controllers"
            | "observers" | "fxAttributes" | "attachments" | "particleSystems" | "particleEmitters",
        ) => ObjArray,

        ("EveChildMesh", "name" | "customName") => Str,
        (
            "EveChildMesh",
            "display" | "castShadow" | "inheritOverlayEffects" | "updateAnimation"
            | "useSRT" | "staticTransform",
        ) => Bool,
        ("EveChildMesh", "lowestLodVisible" | "reflectionMode" | "displayFilter") => I32,
        ("EveChildMesh", "minScreenSize" | "sortValueScale" | "sortValueOffset") => F32,
        ("EveChildMesh", "translation" | "scaling") => Vec3,
        ("EveChildMesh", "rotation") => Vec4,
        ("EveChildMesh", "localTransform") => Mat4,
        ("EveChildMesh", "mesh" | "damageOverlay" | "animationUpdater" | "inheritProperties") => Obj,
        (
            "EveChildMesh",
            "lights" | "transformModifiers" | "overlayEffects" | "decals" | "attachments",
        ) => ObjArray,

        ("EveChildQuad", "name" | "customName") => Str,
        ("EveChildQuad", "display" | "useSRT" | "staticTransform") => Bool,
        ("EveChildQuad", "brightness" | "minScreenSize" | "flareBrightness") => F32,
        ("EveChildQuad", "translation" | "scaling") => Vec3,
        ("EveChildQuad", "rotation" | "color" | "viewRotation") => Vec4,
        ("EveChildQuad", "localTransform") => Mat4,
        ("EveChildQuad", "effect") => Obj,

        ("Tr2Mesh", "name" | "geometryResPath") => Str,
        ("Tr2Mesh", "deferGeometryLoad") => Bool,
        ("Tr2Mesh", "meshIndex") => I32,
        (
            "Tr2Mesh",
            "opaqueAreas" | "transparentAreas" | "additiveAreas" | "decalAreas"
            | "depthAreas" | "distortionAreas" | "pickAreas" | "opaquePrepassAreas",
        ) => ObjArray,

        ("Tr2MeshArea", "name") => Str,
        ("Tr2MeshArea", "display" | "reversed" | "useSHLighting" | "castsShadows") => Bool,
        ("Tr2MeshArea", "index" | "count") => I32,
        ("Tr2MeshArea", "effect") => Obj,

        ("Tr2Effect", "name" | "effectFilePath") => Str,
        ("Tr2Effect", "parameters" | "resources") => ObjArray,
        ("Tr2Effect", "options" | "samplerOverrides") => StridedBlob,
        ("Tr2Effect", "constParameters") => ConstParamArray,

        ("TriTextureParameter", "name" | "resourcePath") => Str,
        ("Tr2Vector4Parameter", "name") => Str,
        ("Tr2Vector4Parameter", "value") => Vec4,
        ("Tr2ConstantEffectParameter", "name") => Str,
        ("Tr2ConstantEffectParameter", "value") => Vec4,
        ("Tr2FloatParameter", "name") => Str,
        ("Tr2FloatParameter", "value") => F32,

        ("Tr2PointLight" | "Tr2SpotLight", "name" | "texturePath") => Str,
        ("Tr2PointLight" | "Tr2SpotLight", "display" | "isVolumetric") => Bool,
        ("Tr2PointLight" | "Tr2SpotLight", "flags" | "boneIndex") => I32,
        (
            "Tr2PointLight" | "Tr2SpotLight",
            "radius" | "innerRadius" | "brightness" | "innerAngle" | "outerAngle"
            | "noiseAmplitude" | "noiseFrequency" | "noiseOctaves" | "startTime",
        ) => F32,
        ("Tr2PointLight" | "Tr2SpotLight", "position") => Vec3,
        ("Tr2PointLight" | "Tr2SpotLight", "color" | "rotation") => Vec4,
        ("EveChildModifierSRT", "scaling" | "translation") => Vec3,
        ("EveChildModifierSRT", "rotation") => Vec4,
        ("EveSOFDataHullChildSet", "visibilityGroup") => Str,
        ("EveSOFDataHullChildSet", "items") => ObjArray,
        ("EveSOFDataHullChildSetItem", "redFilePath" | "name") => Str,
        ("EveSOFDataHullController", "path") => Str,
        ("EveSOFDataHullDecalSet", "name" | "visibilityGroup") => Str,
        ("EveSOFDataHullDecalSet", "items") => ObjArray,
        ("EveSOFDataHullDecalSetItem", "name") => Str,
        (
            "EveSOFDataHullDecalSetItem",
            "boneIndex" | "glowColorType" | "logoType" | "meshIndex" | "usage",
        ) => I32,
        ("EveSOFDataHullDecalSetItem", "position" | "scaling") => Vec3,
        ("EveSOFDataHullDecalSetItem", "rotation") => Vec4,
        ("EveSOFDataHullDecalSetItem", "indexBuffers" | "parameters" | "textures") => ObjArray,
        ("EveSOFDataDecalIndexBuffer", "indexBuffer") => IndexArray,
        ("EveSOFDataHullHazeSet", "name" | "visibilityGroup") => Str,
        ("EveSOFDataHullHazeSet", "hazeType") => I32,
        ("EveSOFDataHullHazeSet", "skinned") => Bool,
        ("EveSOFDataHullHazeSet", "items") => ObjArray,
        ("EveSOFDataHullHazeSetItem", "name") => Str,
        ("EveSOFDataHullHazeSetItem", "boneIndex" | "colorType" | "groupIndex") => I32,
        ("EveSOFDataHullHazeSetItem", "boosterGainInfluence") => Bool,
        (
            "EveSOFDataHullHazeSetItem",
            "hazeBrightness" | "hazeFalloff" | "saturation" | "sourceBrightness" | "sourceSize",
        ) => F32,
        ("EveSOFDataHullHazeSetItem", "position" | "scaling") => Vec3,
        ("EveSOFDataHullHazeSetItem", "rotation") => Vec4,
        ("EveSOFDataHullHazeSetItem", "lights") => ObjArray,
        ("EveSOFDataHullLocator", "name") => Str,
        ("EveSOFDataHullLocator", "transform") => Mat4,
        ("EveSOFDataHullLocatorSet", "name") => Str,
        ("EveSOFDataHullLocatorSet", "locators") => ObjArray,
        ("EveSOFDataTransform", "boneIndex") => I32,
        ("EveSOFDataTransform", "position") => Vec3,
        ("EveSOFDataTransform", "rotation") => Vec4,
        ("EveSOFDataHullSoundEmitter", "name" | "prefix") => Str,
        ("EveSOFDataHullSoundEmitter", "attenuationScalingFactor") => F32,
        ("EveSOFDataHullSoundEmitter", "position") => Vec3,
        ("EveSOFDataHullSoundEmitter", "rotation") => Vec4,
        ("EveSOFDataPointLightAttachment", "translation") => Vec3,
        ("EveSOFDataPointLightAttachment", "rotation") => Vec4,
        (
            "EveSOFDataPointLightAttachment",
            "innerScaleMultiplier" | "intensity" | "outerScaleMultiplier" | "saturation",
        ) => F32,
        (
            "EveSOFDataSpotLightAttachment",
            "innerAngleMultiplier"
            | "innerScaleMultiplier"
            | "intensity"
            | "outerAngleMultiplier"
            | "outerScaleMultiplier",
        ) => F32,
        _ => return None,
    })
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
    strings: Vec<String>,
    refs: HashMap<u32, BlackObject>,
    max_id: u32,
}

impl<'a> Cursor<'a> {
    fn read_u8(&mut self) -> Result<u8> {
        if self.pos >= self.data.len() {
            bail!("Unexpected EOF in .black");
        }
        let v = self.data[self.pos];
        self.pos += 1;
        Ok(v)
    }

    fn read_u16(&mut self) -> Result<u16> {
        if self.pos + 2 > self.data.len() {
            bail!("Unexpected EOF in .black");
        }
        let v = u16::from_le_bytes(self.data[self.pos..self.pos + 2].try_into().unwrap());
        self.pos += 2;
        Ok(v)
    }

    fn read_u32(&mut self) -> Result<u32> {
        if self.pos + 4 > self.data.len() {
            bail!("Unexpected EOF in .black");
        }
        let v = u32::from_le_bytes(self.data[self.pos..self.pos + 4].try_into().unwrap());
        self.pos += 4;
        Ok(v)
    }

    fn read_i32(&mut self) -> Result<i32> {
        Ok(self.read_u32()? as i32)
    }

    fn read_f32(&mut self) -> Result<f32> {
        Ok(f32::from_bits(self.read_u32()?))
    }

    fn read_str_ref(&mut self) -> Result<String> {
        let idx = self.read_u16()? as usize;
        self.strings
            .get(idx)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("Invalid .black string index {idx}"))
    }

    fn is_new_obj(&self, parent_end: usize) -> bool {
        if self.pos + 6 > parent_end {
            return false;
        }
        let sz = u32::from_le_bytes(self.data[self.pos..self.pos + 4].try_into().unwrap()) as usize;
        if sz < 2 || self.pos + 4 + sz > parent_end {
            return false;
        }
        let ti =
            u16::from_le_bytes(self.data[self.pos + 4..self.pos + 6].try_into().unwrap()) as usize;
        let Some(t) = self.strings.get(ti) else {
            return false;
        };
        t.len() >= 3
            && t.as_bytes()[0].is_ascii_uppercase()
            && t.bytes().all(|b| b.is_ascii_alphanumeric())
    }

    fn read_object(&mut self, parent_end: usize) -> Result<BlackObject> {
        let id = self.read_u32()?;
        // Exact Carbon `BlackWriter` back-reference handling (even across skipped subtrees):
        if id == 0 {
            return Ok(BlackObject {
                id: 0,
                type_name: String::new(),
                fields: HashMap::new(),
            });
        }
        if id <= self.max_id || !self.is_new_obj(parent_end) {
            return Ok(self.refs.get(&id).cloned().unwrap_or(BlackObject {
                id,
                type_name: String::new(),
                fields: HashMap::new(),
            }));
        }
        self.max_id = id;
        let byte_size = self.read_u32()? as usize;
        let end = self.pos + byte_size;
        if end > self.data.len() {
            bail!(
                "Object id={id} extends beyond .black EOF (end={end}, len={})",
                self.data.len()
            );
        }
        let type_name = self.read_str_ref()?;
        let mut fields = HashMap::new();

        // Only recursively parse the types we care about; skip unused subtrees cleanly via `end`!
        let interesting = matches!(
            type_name.as_str(),
            "EveSOFDataHull"
                | "EveSOFDataHullArea"
                | "EveSOFDataInstancedMesh"
                | "EveSOFDataTexture"
                | "EveSOFDataParameter"
                | "EveSOFDataHullBooster"
                | "EveSOFDataHullBoosterItem"
                | "EveSOFDataHullSpriteSet"
                | "EveSOFDataHullSpriteSetItem"
                | "EveSOFDataHullSpriteLineSet"
                | "EveSOFDataHullSpriteLineSetItem"
                | "EveSOFDataHullSpotlightSet"
                | "EveSOFDataHullSpotlightSetItem"
                | "EveSOFDataHullLightSet"
                | "EveSOFDataHullLightSetItem"
                | "EveSOFDataHullLightSetTexturedPointLight"
                | "EveSOFDataHullPlaneSet"
                | "EveSOFDataHullPlaneSetItem"
                | "EveSOFDataHullHazeSet"
                | "EveSOFDataHullHazeSetItem"
                | "EveSOFDataHullBanner"
                | "EveSOFDataHullBannerSet"
                | "EveSOFDataHullBannerSetItem"
                | "EveSOFDataHullChild"
                | "EveChildContainer"
                | "EveChildMesh"
                | "EveChildQuad"
                | "EveChildModifierSRT"
                | "EveSOFDataHullDecalSet"
                | "EveSOFDataHullDecalSetItem"
                | "EveSOFDataDecalIndexBuffer"
                | "Tr2Mesh"
                | "Tr2MeshArea"
                | "Tr2Effect"
                | "TriTextureParameter"
                | "Tr2Vector4Parameter"
                | "Tr2ConstantEffectParameter"
                | "Tr2FloatParameter"
                | "Tr2PointLight"
                | "Tr2SpotLight"
                | "EveSOFDataFaction"
                | "EveSOFDataFactionChild"
                | "EveSOFDataFactionPlaneSet"
                | "EveSOFDataFactionSpotlightSet"
                | "EveSOFDataFactionVisibilityGroupSet"
                | "EveSOFDataGenericString"
                | "EveSOFDataLogoSet"
                | "EveSOFDataLogo"
                | "EveSOFDataArea"
                | "EveSOFDataAreaMaterial"
                | "EveSOFDataFactionColorSet"
                | "EveSOFDataMaterial"
        );

        if interesting {
            while self.pos < end {
                let field_name = self.read_str_ref()?;
                let Some(kind) = lookup_field(&type_name, &field_name) else {
                    // Unknown trailing field inside an object: jump cleanly to end of this object.
                    // (Every .black object is length-prefixed, so sibling/parent parsing never desyncs.)
                    self.pos = end;
                    break;
                };
                let val = match kind {
                    FieldKind::Str => BlackValue::Str(self.read_str_ref()?),
                    FieldKind::Bool => BlackValue::Bool(self.read_u8()? != 0),
                    FieldKind::I32 => BlackValue::Int(self.read_i32()?),
                    FieldKind::F32 => BlackValue::Float(self.read_f32()?),
                    FieldKind::Vec2 => BlackValue::Vec3([self.read_f32()?, self.read_f32()?, 0.0]),
                    FieldKind::Vec3 => {
                        BlackValue::Vec3([self.read_f32()?, self.read_f32()?, self.read_f32()?])
                    }
                    FieldKind::Vec4 => BlackValue::Vec4([
                        self.read_f32()?,
                        self.read_f32()?,
                        self.read_f32()?,
                        self.read_f32()?,
                    ]),
                    FieldKind::Mat4 => {
                        let mut m = [[0.0f32; 4]; 4];
                        for row in &mut m {
                            for cell in row.iter_mut() {
                                *cell = self.read_f32()?;
                            }
                        }
                        BlackValue::Mat4(m)
                    }
                    FieldKind::Obj => BlackValue::Obj(self.read_object(end)?),
                    FieldKind::ObjArray => {
                        let count = self.read_u32()? as usize;
                        let mut items = Vec::with_capacity(count.min(4096));
                        for _ in 0..count {
                            items.push(BlackValue::Obj(self.read_object(end)?));
                        }
                        BlackValue::Array(items)
                    }
                    FieldKind::InstanceArray => {
                        let count = self.read_u32()? as usize;
                        let stride = self.read_u16()? as usize;
                        if self.pos + count * stride > end {
                            bail!(
                                "InstanceArray {type_name}.{field_name}: count={count} stride={stride} exceeds end={end} (pos={})",
                                self.pos
                            );
                        }
                        let mut insts = Vec::with_capacity(count);
                        for _ in 0..count {
                            let start = self.pos;
                            let mut row = [0.0f32; 11];
                            let floats = (stride / 4).min(11);
                            for k in 0..floats {
                                row[k] = self.read_f32()?;
                            }
                            self.pos = start + stride;
                            insts.push(row);
                        }
                        BlackValue::Instances(insts)
                    }
                    FieldKind::IndexArray => {
                        // Carbon `be.ATTR_BINARY` (`ICustomPersist`): prefixed by byteSize (u32), not count!
                        let byte_size = self.read_u32()? as usize;
                        if self.pos + byte_size > end {
                            bail!("IndexArray {type_name}.{field_name} byte_size={byte_size} exceeds end");
                        }
                        let start = self.pos;
                        let count = byte_size / 4;
                        let mut idx = Vec::with_capacity(count);
                        for _ in 0..count {
                            idx.push(self.read_u32()?);
                        }
                        self.pos = start + byte_size;
                        BlackValue::IndexBuffer(idx)
                    }
                    FieldKind::StridedBlob => {
                        let count = self.read_u32()? as usize;
                        let stride = self.read_u16()? as usize;
                        let skip = count.saturating_mul(stride);
                        if self.pos + skip > end {
                            bail!("StridedBlob {type_name}.{field_name} exceeds end");
                        }
                        self.pos += skip;
                        BlackValue::Array(Vec::new())
                    }
                    FieldKind::ConstParamArray => {
                        let count = self.read_u32()? as usize;
                        let stride = self.read_u16()? as usize;
                        let total = count.saturating_mul(stride);
                        if self.pos + total > end {
                            bail!("ConstParamArray {type_name}.{field_name} exceeds end");
                        }
                        let mut items = Vec::with_capacity(count);
                        for _ in 0..count {
                            let rec_start = self.pos;
                            if stride >= 20 {
                                let name = self.read_str_ref().unwrap_or_default();
                                // Floats live in the last 16 bytes of the 24-byte (or 20-byte) record
                                self.pos = rec_start + stride - 16;
                                let v = [
                                    self.read_f32()?,
                                    self.read_f32()?,
                                    self.read_f32()?,
                                    self.read_f32()?,
                                ];
                                let mut m = HashMap::new();
                                m.insert("name".into(), BlackValue::Str(name));
                                m.insert("value".into(), BlackValue::Vec4(v));
                                items.push(BlackValue::Obj(BlackObject {
                                    id: 0,
                                    type_name: "Tr2ConstantEffectParameter".into(),
                                    fields: m,
                                }));
                            }
                            self.pos = rec_start + stride;
                        }
                        BlackValue::Array(items)
                    }
                };
                if self.pos > end {
                    bail!(
                        "Overran object {type_name} while reading field '{field_name}' (pos={} > end={end})",
                        self.pos
                    );
                }
                fields.insert(field_name, val);
            }
        }
        self.pos = end;
        let obj = BlackObject {
            id,
            type_name,
            fields,
        };
        self.refs.insert(id, obj.clone());
        Ok(obj)
    }
}

/// Parses an EVE Online `.black` binary file into its root `BlackObject`.
pub fn parse_black(data: &[u8]) -> Result<BlackObject> {
    if data.len() < 16 {
        bail!("Truncated .black file");
    }
    let magic = u32::from_le_bytes(data[0..4].try_into().unwrap());
    if magic != 0xB1AC_F11E {
        bail!("Invalid .black magic 0x{magic:08X}");
    }
    let version = u32::from_le_bytes(data[4..8].try_into().unwrap());
    if version != 1 {
        bail!("Unsupported .black version {version}");
    }
    let str_table_len = u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize;
    let str_count = u16::from_le_bytes(data[12..14].try_into().unwrap()) as usize;
    let data_start = 12 + str_table_len;
    if data_start + 4 > data.len() {
        bail!("Invalid .black string table length");
    }

    let mut strings = Vec::with_capacity(str_count);
    let mut sp = 14usize;
    for _ in 0..str_count {
        let end = data[sp..data_start]
            .iter()
            .position(|&b| b == 0)
            .map(|p| sp + p)
            .unwrap_or(data_start);
        strings.push(String::from_utf8_lossy(&data[sp..end]).into_owned());
        sp = end + 1;
    }

    // Comments block: u32 byte_len followed by byte_len bytes
    let comments_len = u32::from_le_bytes(data[data_start..data_start + 4].try_into().unwrap()) as usize;
    let obj_start = data_start + 4 + comments_len;

    let mut cursor = Cursor {
        data,
        pos: obj_start,
        strings,
        refs: HashMap::new(),
        max_id: 0,
    };
    cursor.read_object(data.len())
}
