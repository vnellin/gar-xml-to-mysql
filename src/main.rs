// Программа для конвертации XML файлов ГАР (Государственный адресный реестр) в MySQL базу данных
// Автоматически определяет тип XML файла, создает соответствующие таблицы и загружает данные
// Поддерживает отслеживание обработанных файлов с возможностью пропуска уже обработанных

use quick_xml::events::Event;
use quick_xml::reader::Reader;
use std::env;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::fs;
use std::collections::{HashSet, HashMap, hash_map::Entry};
use mysql::*;
use mysql::prelude::*;
use mysql::prelude::ToValue;
use mysql::Value;
use dotenv::dotenv;

// Структура для хранения данных об адресном объекте из XML файла ADDRESSOBJECTS
#[derive(Debug, Default)]
struct AddressObject {
    id: i64,                    // Уникальный идентификатор
    object_id: i64,             // Идентификатор объекта
    object_guid: String,        // Глобальный уникальный идентификатор
    change_id: i64,             // Идентификатор изменения
    name: String,               // Наименование объекта
    type_name: String,          // Тип объекта (улица, дом и т.д.)
    level: i32,                 // Уровень в иерархии
    oper_type_id: i32,          // Тип операции (добавление, изменение, удаление)
    prev_id: i64,               // Предыдущий идентификатор в цепочке
    next_id: i64,               // Следующий идентификатор в цепочке
    update_date: String,        // Дата обновления
    start_date: String,         // Дата начала действия
    end_date: String,           // Дата окончания действия
    is_actual: bool,            // Фактический статус
    is_active: bool,            // Активность объекта
    region: Option<i32>,        // Код региона (определяется из пути к файлу)
}

// Структура для хранения типов адресных объектов из XML файла ADDRESSOBJECTTYPES
#[derive(Debug, Default)]
struct AddressObjectType {
    id: i64,                    // Уникальный идентификатор типа
    level: i32,                 // Уровень типа в иерархии
    name: String,               // Полное наименование типа
    shortname: String,          // Краткое наименование (аббревиатура)
    description: String,        // Описание типа
    update_date: String,        // Дата обновления
    start_date: String,         // Дата начала действия
    end_date: String,           // Дата окончания действия
    is_active: bool,            // Активность типа
}

// Перечисление типов XML файлов ГАР
// Каждый вариант соответствует определенному типу данных в системе
enum XmlFileType {
    AddressObjects,        // Адресные объекты
    AddressObjectTypes,    // Типы адресных объектов
    HouseTypes,            // Типы домов
    ApartmentTypes,        // Типы квартир
    ObjectLevels,          // Уровни объектов
    OperationTypes,        // Типы операций
    ParamTypes,           // Типы параметров
    RoomTypes,            // Типы помещений
    NormativeDocsKinds,   // Виды нормативных документов
    NormativeDocsTypes,   // Типы нормативных документов
    AddHouseTypes,        // Типы дополнительных домов
    Houses,               // Дома
    Apartments,           // Квартиры
    Rooms,                // Помещения
    Steads,               // Земельные участки
    Carplaces,            // Машиноместа
    AddrObjParams,        // Параметры адресных объектов
    ApartmentsParams,     // Параметры квартир
    HousesParams,         // Параметры домов
    CarplacesParams,      // Параметры машиномест
    RoomsParams,          // Параметры помещений
    SteadsParams,         // Параметры земельных участков
    AddrObjDivision,      // Деление адресных объектов
    AdmHierarchy,         // Административная иерархия
    MunHierarchy,         // Муниципальная иерархия
    NormativeDocs,        // Нормативные документы
    ReestrObjects,        // Объекты реестра
    ChangeHistory,        // История изменений
    Unknown,              // Неизвестный тип файла
}

// Реализация методов для типа XmlFileType
impl XmlFileType {
    // Возвращает имя таблицы в MySQL, соответствующее типу XML файла
    fn table_name(&self) -> &'static str {
        match self {
            XmlFileType::AddressObjects => "address_objects",
            XmlFileType::AddressObjectTypes => "address_object_types",
            XmlFileType::HouseTypes => "house_types",
            XmlFileType::ApartmentTypes => "apartment_types",
            XmlFileType::ObjectLevels => "object_levels",
            XmlFileType::OperationTypes => "operation_types",
            XmlFileType::ParamTypes => "param_types",
            XmlFileType::RoomTypes => "room_types",
            XmlFileType::NormativeDocsKinds => "normative_docs_kinds",
            XmlFileType::NormativeDocsTypes => "normative_docs_types",
            XmlFileType::AddHouseTypes => "add_house_types",
            XmlFileType::Houses => "houses",
            XmlFileType::Apartments => "apartments",
            XmlFileType::Rooms => "rooms",
            XmlFileType::Steads => "steads",
            XmlFileType::Carplaces => "carplaces",
            XmlFileType::AddrObjParams => "addr_obj_params",
            XmlFileType::ApartmentsParams => "apartments_params",
            XmlFileType::HousesParams => "houses_params",
            XmlFileType::CarplacesParams => "carplaces_params",
            XmlFileType::RoomsParams => "rooms_params",
            XmlFileType::SteadsParams => "steads_params",
            XmlFileType::AddrObjDivision => "addr_obj_division",
            XmlFileType::AdmHierarchy => "adm_hierarchy",
            XmlFileType::MunHierarchy => "mun_hierarchy",
            XmlFileType::NormativeDocs => "normative_docs",
            XmlFileType::ReestrObjects => "reestr_objects",
            XmlFileType::ChangeHistory => "change_history",
            XmlFileType::Unknown => "unknown",
        }
    }
    
    // Определяет, требует ли данный тип файла добавления кода региона в таблицу
    // Регион добавляется для файлов, которые распределены по регионам (01-99)
    fn needs_region(&self) -> bool {
        match self {
            XmlFileType::AddressObjects => true,
            XmlFileType::Houses => true,
            XmlFileType::Apartments => true,
            XmlFileType::Rooms => true,
            XmlFileType::Steads => true,
            XmlFileType::Carplaces => true,
            XmlFileType::AddrObjParams => true,
            XmlFileType::ApartmentsParams => true,
            XmlFileType::HousesParams => true,
            XmlFileType::CarplacesParams => true,
            XmlFileType::RoomsParams => true,
            XmlFileType::SteadsParams => true,
            XmlFileType::AddrObjDivision => true,
            XmlFileType::AdmHierarchy => true,
            XmlFileType::MunHierarchy => true,
            XmlFileType::NormativeDocs => true,
            XmlFileType::ReestrObjects => true,
            XmlFileType::ChangeHistory => true,
            _ => false,
        }
    }
}

// Парсинг строки в i64 с обработкой ошибок (возвращает 0 при ошибке)
fn parse_i64(s: &str) -> i64 {
    s.parse().unwrap_or(0)
}

fn parse_i32(s: &str) -> i32 {
    s.parse().unwrap_or(0)
}

fn parse_bool(s: &str) -> bool {
    match s.to_lowercase().as_str() {
        "1" | "true" => true,
        "0" | "false" => false,
        _ => false,
    }
}

fn detect_xml_type(file_path: &str) -> Result<XmlFileType, Box<dyn std::error::Error>> {
    let file = File::open(file_path)?;
    let reader = BufReader::new(file);
    let mut xml_reader = Reader::from_reader(reader);
    xml_reader.config_mut().trim_text(true);

    let mut buf = Vec::new();
    loop {
        match xml_reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                match e.name().as_ref() {
                    b"ADDRESSOBJECTS" => return Ok(XmlFileType::AddressObjects),
                    b"ADDRESSOBJECTTYPES" => return Ok(XmlFileType::AddressObjectTypes),
                    b"HOUSETYPES" => {
                        if file_path.contains("ADDHOUSE") {
                            return Ok(XmlFileType::AddHouseTypes);
                        } else {
                            return Ok(XmlFileType::HouseTypes);
                        }
                    }
                    b"APARTMENTTYPES" => return Ok(XmlFileType::ApartmentTypes),
                    b"OBJECTLEVELS" => return Ok(XmlFileType::ObjectLevels),
                    b"OPERATIONTYPES" => return Ok(XmlFileType::OperationTypes),
                    b"PARAMTYPES" => return Ok(XmlFileType::ParamTypes),
                    b"ROOMTYPES" => return Ok(XmlFileType::RoomTypes),
                    b"NORMATIVE_DOCS_KINDS" => return Ok(XmlFileType::NormativeDocsKinds),
                    b"NORMATIVE_DOCS_TYPES" => return Ok(XmlFileType::NormativeDocsTypes),
                    b"NDOCTYPES" => return Ok(XmlFileType::NormativeDocsTypes),
                    b"NDOCKINDS" => return Ok(XmlFileType::NormativeDocsKinds),
                    b"HOUSES" => return Ok(XmlFileType::Houses),
                    b"APARTMENTS" => return Ok(XmlFileType::Apartments),
                    b"ROOMS" => return Ok(XmlFileType::Rooms),
                    b"STEADS" => return Ok(XmlFileType::Steads),
                    b"CARPLACES" => return Ok(XmlFileType::Carplaces),
                    b"PARAMS" => {
                        if file_path.contains("ADDR_OBJ_PARAMS") {
                            return Ok(XmlFileType::AddrObjParams);
                        } else if file_path.contains("APARTMENTS_PARAMS") {
                            return Ok(XmlFileType::ApartmentsParams);
                        } else if file_path.contains("HOUSES_PARAMS") {
                            return Ok(XmlFileType::HousesParams);
                        } else if file_path.contains("CARPLACES_PARAMS") {
                            return Ok(XmlFileType::CarplacesParams);
                        } else if file_path.contains("ROOMS_PARAMS") {
                            return Ok(XmlFileType::RoomsParams);
                        } else if file_path.contains("STEADS_PARAMS") {
                            return Ok(XmlFileType::SteadsParams);
                        } else {
                            return Ok(XmlFileType::Unknown);
                        }
                    }
                    b"ITEMS" => {
                        if file_path.contains("ADDR_OBJ_DIVISION") {
                            return Ok(XmlFileType::AddrObjDivision);
                        } else if file_path.contains("MUN_HIERARCHY") {
                            return Ok(XmlFileType::MunHierarchy);
                        } else if file_path.contains("ADM_HIERARCHY") {
                            return Ok(XmlFileType::AdmHierarchy);
                        } else if file_path.contains("CHANGE_HISTORY") {
                            return Ok(XmlFileType::ChangeHistory);
                        } else {
                            return Ok(XmlFileType::Unknown);
                        }
                    }
                    b"NORMDOCS" => return Ok(XmlFileType::NormativeDocs),
                    b"ADDR_OBJ_DIVISION" => return Ok(XmlFileType::AddrObjDivision),
                    b"ADM_HIERARCHY" => return Ok(XmlFileType::AdmHierarchy),
                    b"MUN_HIERARCHY" => return Ok(XmlFileType::MunHierarchy),
                    b"NORMATIVE_DOCS" => return Ok(XmlFileType::NormativeDocs),
                    b"REESTR_OBJECTS" => return Ok(XmlFileType::ReestrObjects),
                    b"CHANGE_HISTORY" => return Ok(XmlFileType::ChangeHistory),
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(e.into()),
            _ => {}
        }
        buf.clear();
    }
    Ok(XmlFileType::Unknown)
}

fn create_address_objects_table(conn: &mut PooledConn) -> Result<(), mysql::Error> {
    let create_sql = "
        CREATE TABLE IF NOT EXISTS address_objects (
            `id` BIGINT,
            `object_id` BIGINT,
            `object_guid` VARCHAR(100),
            `change_id` BIGINT,
            `name` VARCHAR(255),
            `type_name` VARCHAR(50),
            `level` INT,
            `oper_type_id` INT,
            `prev_id` BIGINT,
            `next_id` BIGINT,
            `update_date` DATE,
            `start_date` DATE,
            `end_date` DATE,
            `is_actual` BOOLEAN,
            `is_active` BOOLEAN,
            `region` INT
        )";
    conn.query_drop(create_sql)?;
    Ok(())
}

fn create_address_object_types_table(conn: &mut PooledConn) -> Result<(), mysql::Error> {
    let create_sql = "
        CREATE TABLE IF NOT EXISTS address_object_types (
            `id` BIGINT,
            `level` INT,
            `name` VARCHAR(255),
            `shortname` VARCHAR(50),
            `description` VARCHAR(255),
            `update_date` DATE,
            `start_date` DATE,
            `end_date` DATE,
            `is_active` BOOLEAN
        )";
    conn.query_drop(create_sql)?;
    Ok(())
}

fn create_files_table(conn: &mut PooledConn) -> Result<(), mysql::Error> {
    let create_sql = "
        CREATE TABLE IF NOT EXISTS files (
            `id` INT AUTO_INCREMENT PRIMARY KEY,
            `filename` VARCHAR(512) UNIQUE,
            `added` DATETIME DEFAULT CURRENT_TIMESTAMP,
            `parsed` TINYINT DEFAULT 0,
            `error_message` TEXT,
            `last_processed` DATETIME NULL,
            INDEX idx_filename (filename),
            INDEX idx_parsed (parsed)
        )";
    conn.query_drop(create_sql)?;
    Ok(())
}

fn check_file_status(conn: &mut PooledConn, filename: &str) -> Result<Option<i8>, mysql::Error> {
    let query = "SELECT parsed FROM files WHERE filename = ?";
    let result: Option<i8> = conn.exec_first(query, (filename,))?;
    Ok(result)
}

fn update_file_status(
    conn: &mut PooledConn,
    filename: &str,
    parsed: i8,
    error_message: Option<&str>,
) -> Result<(), mysql::Error> {
    let existing = check_file_status(conn, filename)?;
    if let Some(_) = existing {
        let query = "
            UPDATE files 
            SET parsed = ?, error_message = ?, last_processed = NOW() 
            WHERE filename = ?";
        conn.exec_drop(query, (parsed, error_message, filename))?;
    } else {
        let query = "
            INSERT INTO files (filename, parsed, error_message, last_processed) 
            VALUES (?, ?, ?, NOW())";
        conn.exec_drop(query, (filename, parsed, error_message))?;
    }
    Ok(())
}

fn should_process_file(conn: &mut PooledConn, filename: &str, force: bool) -> Result<bool, mysql::Error> {
    if force {
        return Ok(true);
    }
    let status = check_file_status(conn, filename)?;
    match status {
        Some(1) => Ok(false), // Already successfully parsed
        _ => Ok(true), // Not processed yet or error state
    }
}

fn process_address_objects(conn: &mut PooledConn, xml_path: &str, region: Option<i32>) -> Result<(), Box<dyn std::error::Error>> {
    create_address_objects_table(conn)?;
    println!("Parsing XML file: {} (region: {:?})", xml_path, region);
    let file = File::open(xml_path)?;
    let reader = BufReader::new(file);
    let mut xml_reader = Reader::from_reader(reader);
    xml_reader.config_mut().trim_text(true);

    let mut buf = Vec::new();
    let mut objects = Vec::new();
    let mut count = 0;

    loop {
        match xml_reader.read_event_into(&mut buf) {
            Ok(Event::Empty(ref e)) if e.name().as_ref() == b"OBJECT" => {
                let mut obj = AddressObject::default();
                for attr in e.attributes() {
                    let attr = attr?;
                    let key = attr.key.as_ref();
                    let value = attr.decode_and_unescape_value(&xml_reader)?;
                    match key {
                        b"ID" => obj.id = parse_i64(&value),
                        b"OBJECTID" => obj.object_id = parse_i64(&value),
                        b"OBJECTGUID" => obj.object_guid = value.to_string(),
                        b"CHANGEID" => obj.change_id = parse_i64(&value),
                        b"NAME" => obj.name = value.to_string(),
                        b"TYPENAME" => obj.type_name = value.to_string(),
                        b"LEVEL" => obj.level = parse_i32(&value),
                        b"OPERTYPEID" => obj.oper_type_id = parse_i32(&value),
                        b"PREVID" => obj.prev_id = parse_i64(&value),
                        b"NEXTID" => obj.next_id = parse_i64(&value),
                        b"UPDATEDATE" => obj.update_date = value.to_string(),
                        b"STARTDATE" => obj.start_date = value.to_string(),
                        b"ENDDATE" => obj.end_date = value.to_string(),
                        b"ISACTUAL" => obj.is_actual = parse_bool(&value),
                        b"ISACTIVE" => obj.is_active = parse_bool(&value),
                        _ => {}
                    }
                }
                obj.region = region;
                objects.push(obj);
                count += 1;
                if count % 1000 == 0 {
                    println!("Processed {} objects", count);
                    insert_address_objects(conn, &objects)?;
                    objects.clear();
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                eprintln!("Error at position {}: {:?}", xml_reader.buffer_position(), e);
                break;
            }
            _ => {}
        }
        buf.clear();
    }

    if !objects.is_empty() {
        insert_address_objects(conn, &objects)?;
    }

    println!("Total processed: {} address objects", count);
    Ok(())
}

fn insert_address_objects(conn: &mut PooledConn, objects: &[AddressObject]) -> Result<(), mysql::Error> {
    let mut tx = conn.start_transaction(TxOpts::default())?;
    let stmt = "INSERT INTO address_objects (`id`, `object_id`, `object_guid`, `change_id`, `name`, `type_name`, `level`, `oper_type_id`, `prev_id`, `next_id`, `update_date`, `start_date`, `end_date`, `is_actual`, `is_active`, `region`) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
    for obj in objects {
        let params: &[&dyn ToValue] = &[
            &obj.id,
            &obj.object_id,
            &obj.object_guid,
            &obj.change_id,
            &obj.name,
            &obj.type_name,
            &obj.level,
            &obj.oper_type_id,
            &obj.prev_id,
            &obj.next_id,
            &obj.update_date,
            &obj.start_date,
            &obj.end_date,
            &obj.is_actual,
            &obj.is_active,
            &obj.region,
        ];
        tx.exec_drop(stmt, params)?;
    }
    tx.commit()?;
    Ok(())
}

fn process_address_object_types(conn: &mut PooledConn, xml_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    create_address_object_types_table(conn)?;
    println!("Parsing XML file: {}", xml_path);
    let file = File::open(xml_path)?;
    let reader = BufReader::new(file);
    let mut xml_reader = Reader::from_reader(reader);
    xml_reader.config_mut().trim_text(true);

    let mut buf = Vec::new();
    let mut objects = Vec::new();
    let mut count = 0;

    loop {
        match xml_reader.read_event_into(&mut buf) {
            Ok(Event::Empty(ref e)) if e.name().as_ref() == b"ADDRESSOBJECTTYPE" => {
                let mut obj = AddressObjectType::default();
                for attr in e.attributes() {
                    let attr = attr?;
                    let key = attr.key.as_ref();
                    let value = attr.decode_and_unescape_value(&xml_reader)?;
                    match key {
                        b"ID" => obj.id = parse_i64(&value),
                        b"LEVEL" => obj.level = parse_i32(&value),
                        b"NAME" => obj.name = value.to_string(),
                        b"SHORTNAME" => obj.shortname = value.to_string(),
                        b"DESC" => obj.description = value.to_string(),
                        b"UPDATEDATE" => obj.update_date = value.to_string(),
                        b"STARTDATE" => obj.start_date = value.to_string(),
                        b"ENDDATE" => obj.end_date = value.to_string(),
                        b"ISACTIVE" => obj.is_active = parse_bool(&value),
                        _ => {}
                    }
                }
                objects.push(obj);
                count += 1;
                if count % 1000 == 0 {
                    println!("Processed {} object types", count);
                    insert_address_object_types(conn, &objects)?;
                    objects.clear();
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                eprintln!("Error at position {}: {:?}", xml_reader.buffer_position(), e);
                break;
            }
            _ => {}
        }
        buf.clear();
    }

    if !objects.is_empty() {
        insert_address_object_types(conn, &objects)?;
    }

    println!("Total processed: {} address object types", count);
    Ok(())
}

fn insert_address_object_types(conn: &mut PooledConn, objects: &[AddressObjectType]) -> Result<(), mysql::Error> {
    let mut tx = conn.start_transaction(TxOpts::default())?;
    let stmt = "INSERT INTO address_object_types (`id`, `level`, `name`, `shortname`, `description`, `update_date`, `start_date`, `end_date`, `is_active`) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)";
    for obj in objects {
        let params: &[&dyn ToValue] = &[
            &obj.id,
            &obj.level,
            &obj.name,
            &obj.shortname,
            &obj.description,
            &obj.update_date,
            &obj.start_date,
            &obj.end_date,
            &obj.is_active,
        ];
        tx.exec_drop(stmt, params)?;
    }
    tx.commit()?;
    Ok(())
}

fn infer_column_type(attr_name: &str, value: &str) -> String {
    let lower_name = attr_name.to_lowercase();
    if value.is_empty() {
        return "VARCHAR(255)".to_string();
    }
    if lower_name.contains("addnum") || lower_name.contains("addtype") || lower_name.contains("num") ||
       lower_name.contains("oktmo") || lower_name.contains("okato") || lower_name.contains("postal") ||
       lower_name.contains("index") || lower_name.contains("kod") || lower_name == "code" {
        return "VARCHAR(255)".to_string();
    }
    
    // Check if value is numeric
    if let Ok(num) = value.parse::<i64>() {
        // Determine appropriate integer type based on magnitude and attribute name
        if lower_name.contains("id") || lower_name.ends_with("_id") {
            // ID fields: use BIGINT
            return "BIGINT".to_string();
        } else if lower_name.contains("level") || lower_name.contains("type") || lower_name.contains("num") {
            // Level, type, num fields: use INT if fits, otherwise BIGINT
            if num >= i32::MIN as i64 && num <= i32::MAX as i64 {
                return "INT".to_string();
            } else {
                return "BIGINT".to_string();
            }
        } else {
            // Other numeric fields: use INT if fits, otherwise BIGINT
            if num >= i32::MIN as i64 && num <= i32::MAX as i64 {
                return "INT".to_string();
            } else {
                return "BIGINT".to_string();
            }
        }
    }
    
    // Date detection (format YYYY-MM-DD)
    if value.len() == 10 && value.chars().nth(4).unwrap() == '-' && value.chars().nth(7).unwrap() == '-' {
        if let (Some(year), Some(month), Some(day)) = (
            value[0..4].parse::<u32>().ok(),
            value[5..7].parse::<u32>().ok(),
            value[8..10].parse::<u32>().ok(),
        ) {
            if (1..=12).contains(&month) && (1..=31).contains(&day) {
                return "DATE".to_string();
            }
        }
    }
    
    // Boolean detection
    let lower_value = value.to_lowercase();
    if lower_value == "true" || lower_value == "false" || lower_value == "0" || lower_value == "1" {
        return "BOOLEAN".to_string();
    }
    
    // GUID detection (UUID-like)
    if lower_name.contains("guid") && value.len() == 36 && value.contains('-') {
        return "VARCHAR(36)".to_string();
    }
    
    // Attribute name based inference as fallback
    if lower_name.starts_with("is") {
        "BOOLEAN".to_string()
    } else if lower_name.contains("guid") || lower_name.contains("shortname") ||
              lower_name.contains("code") {
        "VARCHAR(255)".to_string()
    } else if lower_name.contains("name") || lower_name.contains("desc") ||
              lower_name.contains("value") || lower_name.contains("type") {
        // For name, description, value, type fields - use larger VARCHAR if needed
        if value.len() > 255 {
            "VARCHAR(1000)".to_string()
        } else {
            "VARCHAR(255)".to_string()
        }
    } else {
        // Default to VARCHAR(255) but adjust length based on value if possible
        if value.len() > 255 {
            "VARCHAR(500)".to_string()
        } else {
            "VARCHAR(255)".to_string()
        }
    }
}

fn to_mysql_value(value: &str, col_type: &str) -> Value {
    let col_type_lower = col_type.to_lowercase();
    if col_type_lower.contains("boolean") || col_type_lower.contains("tinyint(1)") {
        // Convert boolean strings to 0/1
        match value.to_lowercase().as_str() {
            "true" | "1" => Value::Int(1),
            "false" | "0" => Value::Int(0),
            _ => Value::from(value), // fallback
        }
    } else if col_type_lower.contains("int") || col_type_lower.contains("bigint") {
        // Try to parse as integer
        if let Ok(int_val) = value.parse::<i64>() {
            Value::Int(int_val)
        } else {
            Value::from(value)
        }
    } else if col_type_lower.contains("date") {
        // Keep as string, MySQL will parse
        Value::from(value)
    } else {
        Value::from(value)
    }
}

fn process_generic_xml(
    conn: &mut PooledConn, 
    file_path: &str, 
    region: Option<i32>,
    table_name: &str
) -> Result<(), Box<dyn std::error::Error>> {
    println!("Processing generic XML: {} -> table {}", file_path, table_name);
    
    let file = File::open(file_path)?;
    let reader = BufReader::new(file);
    let mut xml_reader = Reader::from_reader(reader);
    xml_reader.config_mut().trim_text(true);
    
    let mut buf = Vec::new();
    let mut attributes = HashSet::new();
    let mut sample_values = std::collections::HashMap::new();
    let mut attr_numeric = HashMap::new();
    let mut root_element_name = String::new();
    let mut data_element_name = String::new();
    let mut has_data = false;
    let mut sample_elements = 0;
    
    loop {
        match xml_reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                let current_name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                
                // Set root element if not set
                if root_element_name.is_empty() {
                    root_element_name = current_name.clone();
                }
                
                // Check if this element has attributes
                let mut has_attrs = false;
                for attr in e.attributes() {
                    has_attrs = true;
                    let attr = attr?;
                    let key = String::from_utf8_lossy(attr.key.as_ref()).to_string();
                    let value = attr.decode_and_unescape_value(&xml_reader)?;
                    
                     attributes.insert(key.clone());
                     let is_numeric = !value.is_empty() && value.parse::<i64>().is_ok();
                     attr_numeric.entry(key.clone())
                         .and_modify(|e| if !is_numeric { *e = false })
                         .or_insert(is_numeric);
                     match sample_values.entry(key) {
                         Entry::Vacant(entry) => {
                             entry.insert(value.to_string());
                         }
                         Entry::Occupied(mut entry) => {
                             if entry.get().is_empty() && !value.is_empty() {
                                 entry.insert(value.to_string());
                             }
                         }
                     }
                }
                
                // If this element has attributes and is different from root, set as data element
                if has_attrs && current_name != root_element_name && data_element_name.is_empty() {
                    data_element_name = current_name;
                }
                
                 has_data = true;
                 if has_attrs {
                     sample_elements += 1;
                     if sample_elements >= 100 {
                         break;
                     }
                 }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                eprintln!("Error at position {}: {:?}", xml_reader.buffer_position(), e);
                break;
            }
            _ => {}
        }
        buf.clear();
    }
    
    // Determine which element name to use for data rows
    let element_name = if !data_element_name.is_empty() {
        data_element_name
    } else {
        root_element_name
    };
    
    if !has_data {
        println!("No data found in file: {}", file_path);
        return Ok(());
    }
    
    if attributes.is_empty() {
        println!("No attributes found in file: {}", file_path);
        return Ok(());
    }
    
    let mut column_defs = Vec::new();
    let mut column_types = HashMap::new();
    for attr in &attributes {
        let lower_name = attr.to_lowercase();
        let is_numeric = attr_numeric.get(attr).copied().unwrap_or(false);
        let col_type = if let Some(sample) = sample_values.get(attr) {
            if lower_name.contains("num") || lower_name.contains("number") || lower_name == "value" ||
               lower_name.contains("oktmo") || lower_name.contains("okato") || lower_name.contains("postal") ||
               lower_name.contains("index") || lower_name.contains("kod") || lower_name == "code" {
                // For columns with 'num', 'number', 'value', or code fields in name, use VARCHAR even if numeric
                "VARCHAR(255)".to_string()
            } else if is_numeric && !sample.is_empty() && sample.parse::<i64>().is_ok() {
                // All sampled values are numeric, decide integer type
                if lower_name.contains("id") || lower_name.ends_with("_id") {
                    "BIGINT".to_string()
                } else if lower_name.contains("level") || lower_name.contains("type") {
                    "INT".to_string()
                } else {
                    "INT".to_string()
                }
            } else {
                infer_column_type(attr, sample)
            }
        } else {
            "VARCHAR(255)".to_string()
        };
        column_types.insert(attr.clone(), col_type.clone());
        column_defs.push(format!("`{}` {}", attr.to_lowercase(), col_type));
    }
    
    if region.is_some() {
        column_defs.push("`region` INT".to_string());
    }
    
    let create_sql = format!(
        "CREATE TABLE IF NOT EXISTS {} ({})",
        table_name,
        column_defs.join(", ")
    );
    
    conn.query_drop(&create_sql)?;
    
    let file2 = File::open(file_path)?;
    let reader2 = BufReader::new(file2);
    let mut xml_reader2 = Reader::from_reader(reader2);
    xml_reader2.config_mut().trim_text(true);
    
    let mut insert_count = 0;
    let batch_size = 1000;
    let mut batch_values: Vec<Vec<Value>> = Vec::new();
    
    let placeholders = attributes.iter()
        .map(|_| "?")
        .collect::<Vec<&str>>()
        .join(", ");
    let mut insert_sql = format!(
        "INSERT INTO {} ({}) VALUES ({})",
        table_name,
        attributes.iter()
            .map(|a| format!("`{}`", a.to_lowercase()))
            .collect::<Vec<String>>()
            .join(", "),
        placeholders
    );
    
    if region.is_some() {
        insert_sql = format!(
            "INSERT INTO {} ({}, `region`) VALUES ({}, ?)",
            table_name,
            attributes.iter()
                .map(|a| format!("`{}`", a.to_lowercase()))
                .collect::<Vec<String>>()
                .join(", "),
            placeholders
        );
    }
    
    let mut tx = conn.start_transaction(TxOpts::default())?;
    
    loop {
        match xml_reader2.read_event_into(&mut buf) {
            Ok(Event::Empty(ref e)) if String::from_utf8_lossy(e.name().as_ref()) == element_name => {
                let mut values: Vec<Value> = Vec::new();
                for attr in &attributes {
                    let mut found = false;
                    for attr_e in e.attributes() {
                        let attr_e = attr_e?;
                        let key = String::from_utf8_lossy(attr_e.key.as_ref());
                        if key == *attr {
                            let value = attr_e.decode_and_unescape_value(&xml_reader2)?;
                            values.push(to_mysql_value(&value, column_types.get(attr).unwrap()));
                            found = true;
                            break;
                        }
                    }
                    if !found {
                         values.push(Value::NULL);
                    }
                }
                
                batch_values.push(values);
                insert_count += 1;
                
                if insert_count % batch_size == 0 {
                    for values in &batch_values {
                        let params: Vec<&dyn ToValue> = if region.is_some() {
                            let mut param_refs: Vec<&dyn ToValue> = values.iter().map(|v| v as &dyn ToValue).collect();
                            param_refs.push(region.as_ref().unwrap());
                            param_refs
                        } else {
                            values.iter().map(|v| v as &dyn ToValue).collect()
                        };
                        tx.exec_drop(&insert_sql, params.as_slice())?;
                    }
                    batch_values.clear();
                    println!("Processed {} records", insert_count);
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                eprintln!("Error at position {}: {:?}", xml_reader2.buffer_position(), e);
                break;
            }
            _ => {}
        }
        buf.clear();
    }
    
    if !batch_values.is_empty() {
        for values in &batch_values {
            let params: Vec<&dyn ToValue> = if region.is_some() {
                let mut param_refs: Vec<&dyn ToValue> = values.iter().map(|v| v as &dyn ToValue).collect();
                param_refs.push(region.as_ref().unwrap());
                param_refs
            } else {
                values.iter().map(|v| v as &dyn ToValue).collect()
            };
            tx.exec_drop(&insert_sql, params.as_slice())?;
        }
    }
    
    tx.commit()?;
    println!("Total processed: {} records into table {}", insert_count, table_name);
    Ok(())
}

fn get_region_from_path(path: &Path) -> Option<i32> {
    if let Some(parent) = path.parent() {
        if let Some(parent_name) = parent.file_name().and_then(|n| n.to_str()) {
            if parent_name.len() == 2 && parent_name.chars().all(|c| c.is_ascii_digit()) {
                return parent_name.parse().ok();
            }
        }
    }
    None
}

fn walk_dir(dir_path: &str, conn: &mut PooledConn, force: bool) -> Result<(), Box<dyn std::error::Error>> {
    for entry in fs::read_dir(dir_path)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            let dir_name = path.file_name().and_then(|n| n.to_str());
            if let Some(name) = dir_name {
                if name.len() == 2 && name.chars().all(|c| c.is_ascii_digit()) {
                    let region: i32 = name.parse().unwrap_or(0);
                    if region >= 1 && region <= 99 {
                        walk_dir(path.to_str().unwrap(), conn, force)?;
                    }
                } else {
                    walk_dir(path.to_str().unwrap(), conn, force)?;
                }
            }
        } else if path.is_file() && path.extension().and_then(|s| s.to_str()).map(|ext| ext.to_lowercase()) == Some("xml".to_string()) {
            let file_path = path.to_str().unwrap();
            
            match should_process_file(conn, file_path, force) {
                Ok(true) => {
                    println!("Processing file: {}", file_path);
                    let file_type = detect_xml_type(file_path);
                    match file_type {
                        Ok(file_type) => {
                            let region = get_region_from_path(&path);
                            let result = match file_type {
                                XmlFileType::AddressObjects => {
                                    process_address_objects(conn, file_path, region)
                                }
                                XmlFileType::AddressObjectTypes => {
                                    process_address_object_types(conn, file_path)
                                }
                                XmlFileType::Unknown => {
                                    eprintln!("Unknown XML file type: {}", file_path);
                                    Err("Unknown XML file type".into())
                                }
                                _ => {
                                    let table_name = file_type.table_name();
                                    process_generic_xml(conn, file_path, region, table_name)
                                }
                            };
                            match result {
                                Ok(_) => {
                                    update_file_status(conn, file_path, 1, None).unwrap_or_else(|e| {
                                        eprintln!("Failed to update file status for {}: {}", file_path, e);
                                    });
                                    println!("Successfully processed {}", file_path);
                                }
                                Err(e) => {
                                    let error_msg = e.to_string();
                                    update_file_status(conn, file_path, -1, Some(&error_msg)).unwrap_or_else(|e| {
                                        eprintln!("Failed to update file status for {}: {}", file_path, e);
                                    });
                                    eprintln!("Error processing {}: {}", file_path, error_msg);
                                }
                            }
                        }
                        Err(e) => {
                            let error_msg = format!("Failed to detect XML type: {}", e);
                            update_file_status(conn, file_path, -1, Some(&error_msg)).unwrap_or_else(|e| {
                                eprintln!("Failed to update file status for {}: {}", file_path, e);
                            });
                            eprintln!("{}", error_msg);
                        }
                    }
                }
                Ok(false) => {
                    println!("Skipping already processed file: {}", file_path);
                }
                Err(e) => {
                    eprintln!("Failed to check file status for {}: {}", file_path, e);
                }
            }
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv().ok();

    let mut args = env::args().skip(1);
    let mut force = false;
    let mut xml_path = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-f" | "--force" => {
                force = true;
            }
            _ => {
                xml_path = Some(arg);
                break;
            }
        }
    }

    let xml_path = xml_path.unwrap_or_else(|| {
        env::var("XML_PATH").unwrap_or_else(|_| "../gar".to_string())
    });

    let db_url = env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set in .env file");

    println!("Connecting to MySQL...");
    let opts = Opts::from_url(&db_url)?;
    let pool = Pool::new(opts)?;
    let mut conn = pool.get_conn()?;
    create_files_table(&mut conn)?;

    let path = Path::new(&xml_path);
    if path.is_file() {
        let filename = xml_path.as_str();
        if should_process_file(&mut conn, filename, force)? {
            let file_type = match detect_xml_type(&xml_path) {
                Ok(ft) => ft,
                Err(e) => {
                    update_file_status(&mut conn, filename, -1, Some(&e.to_string()))?;
                    return Err(e);
                }
            };
            let region = get_region_from_path(&path);
            let result = match file_type {
                XmlFileType::AddressObjects => {
                    println!("Detected ADDRESSOBJECTS file type");
                    process_address_objects(&mut conn, &xml_path, region)
                }
                XmlFileType::AddressObjectTypes => {
                    println!("Detected ADDRESSOBJECTTYPES file type");
                    process_address_object_types(&mut conn, &xml_path)
                }
                XmlFileType::Unknown => {
                    Err("Unknown XML file type".into())
                }
                _ => {
                    let table_name = file_type.table_name();
                    process_generic_xml(&mut conn, &xml_path, region, table_name)
                }
            };
            match result {
                Ok(_) => {
                    update_file_status(&mut conn, filename, 1, None)?;
                    println!("Successfully processed {}", filename);
                }
                Err(e) => {
                    let error_msg = e.to_string();
                    update_file_status(&mut conn, filename, -1, Some(&error_msg))?;
                    return Err(e);
                }
            }
        } else {
            println!("Skipping already processed file: {}", filename);
        }
    } else if path.is_dir() {
        println!("Processing directory: {}", xml_path);
        walk_dir(&xml_path, &mut conn, force)?;
    } else {
        return Err("XML_PATH is neither a file nor a directory".into());
    }

    println!("All files processed successfully");
    Ok(())
}