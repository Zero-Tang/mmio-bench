use core::slice;
use r_efi::efi::{ACPI_10_TABLE_GUID, ACPI_20_TABLE_GUID, SystemTable};

const ACPI_HEADER_LENGTH: usize = 36;
const HPET_TABLE_LENGTH: usize = 56;
const MAX_ACPI_TABLE_LENGTH: usize = 1 << 20;
const HPET_COUNTER_OFFSET: usize = 0xF0;
const HPET_CONFIGURATION_OFFSET: usize = 0x10;

#[derive(Debug)]
pub enum TimerError
{
	AcpiTablesUnavailable,
	HpetTableNotFound,
	InvalidHpetTable,
	UnsupportedHpetAddress,
	InvalidHpetPeriod,
	HpetCounterDidNotEnable,
}

pub struct BenchmarkTimer
{
	counter: *const u8,
	counter_is_64_bit: bool,
	end_value: u64,
	period_femtoseconds: u32,
}

impl BenchmarkTimer
{
	/// # Safety
	/// `system_table` and its configuration tables must be valid UEFI firmware data.
	pub unsafe fn new(system_table: &SystemTable) -> Result<Self, TimerError>
	{
		let hpet_table = find_hpet_table(system_table)?;
		let table_length = unsafe { read_u32(hpet_table, 4) } as usize;
		if !(HPET_TABLE_LENGTH..=MAX_ACPI_TABLE_LENGTH).contains(&table_length)
			|| !unsafe { checksum_is_valid(hpet_table, table_length) }
		{
			return Err(TimerError::InvalidHpetTable);
		}

		let gas_address_space = unsafe { read_u8(hpet_table, 40) };
		let gas_bit_offset = unsafe { read_u8(hpet_table, 42) };
		let gas_access_size = unsafe { read_u8(hpet_table, 43) };
		let address = unsafe { read_u64(hpet_table, 44) };
		if gas_address_space != 0 || gas_bit_offset != 0 || !matches!(gas_access_size, 0 | 4) || address == 0
		{
			return Err(TimerError::UnsupportedHpetAddress);
		}
		let base_address = usize::try_from(address).map_err(|_| TimerError::UnsupportedHpetAddress)?;
		if base_address & 7 != 0
		{
			return Err(TimerError::UnsupportedHpetAddress);
		}

		let base = base_address as *mut u8;
		let capabilities = unsafe { base.cast::<u64>().read_volatile() };
		let period_femtoseconds = (capabilities >> 32) as u32;
		if period_femtoseconds == 0
		{
			return Err(TimerError::InvalidHpetPeriod);
		}
		let counter_is_64_bit = capabilities & (1 << 13) != 0;
		let end_value = if counter_is_64_bit { u64::MAX } else { u32::MAX as u64 };

		let configuration = unsafe { base.add(HPET_CONFIGURATION_OFFSET).cast::<u64>() };
		let current_configuration = unsafe { configuration.read_volatile() };
		unsafe {
			configuration.write_volatile(current_configuration | 1);
		}
		if unsafe { configuration.read_volatile() } & 1 == 0
		{
			return Err(TimerError::HpetCounterDidNotEnable);
		}

		Ok(Self { counter: unsafe { base.add(HPET_COUNTER_OFFSET) }, counter_is_64_bit, end_value, period_femtoseconds })
	}

	pub fn now(&self) -> u64
	{
		unsafe {
			if self.counter_is_64_bit
			{
				self.counter.cast::<u64>().read_volatile()
			}
			else
			{
				u64::from(self.counter.cast::<u32>().read_volatile())
			}
		}
	}

	pub fn elapsed_nanoseconds(&self, start: u64, end: u64) -> Option<u128>
	{
		if start > self.end_value || end > self.end_value
		{
			return None;
		}
		let elapsed_ticks =
			if end >= start { end - start } else { self.end_value.checked_sub(start)?.checked_add(end)?.checked_add(1)? };
		Some(u128::from(elapsed_ticks) * u128::from(self.period_femtoseconds) / 1_000_000)
	}
}

fn find_hpet_table(system_table: &SystemTable) -> Result<*const u8, TimerError>
{
	if system_table.number_of_table_entries == 0 || system_table.configuration_table.is_null()
	{
		return Err(TimerError::AcpiTablesUnavailable);
	}
	let tables = unsafe { slice::from_raw_parts(system_table.configuration_table, system_table.number_of_table_entries) };
	for table in tables
	{
		if table.vendor_guid != ACPI_20_TABLE_GUID && table.vendor_guid != ACPI_10_TABLE_GUID
		{
			continue;
		}
		if table.vendor_table.is_null()
		{
			continue;
		}
		let rsdp = table.vendor_table.cast::<u8>();
		if let Some((root_address, is_xsdt)) = unsafe { root_table_address(rsdp) }
		{
			if let Some(hpet_table) = unsafe { find_hpet_in_root(root_address, is_xsdt) }
			{
				return Ok(hpet_table);
			}
		}
	}
	Err(TimerError::HpetTableNotFound)
}

unsafe fn root_table_address(rsdp: *const u8) -> Option<(u64, bool)>
{
	if rsdp.is_null() || !unsafe { has_signature(rsdp, b"RSD PTR ") } || !unsafe { checksum_is_valid(rsdp, 20) }
	{
		return None;
	}
	let revision = unsafe { read_u8(rsdp, 15) };
	if revision >= 2
	{
		let length = unsafe { read_u32(rsdp, 20) } as usize;
		if !(36..=MAX_ACPI_TABLE_LENGTH).contains(&length) || !unsafe { checksum_is_valid(rsdp, length) }
		{
			return None;
		}
		let xsdt_address = unsafe { read_u64(rsdp, 24) };
		if xsdt_address != 0
		{
			return Some((xsdt_address, true));
		}
	}
	let rsdt_address = u64::from(unsafe { read_u32(rsdp, 16) });
	(rsdt_address != 0).then_some((rsdt_address, false))
}

unsafe fn find_hpet_in_root(root_address: u64, is_xsdt: bool) -> Option<*const u8>
{
	let root_address = usize::try_from(root_address).ok()?;
	let root = root_address as *const u8;
	let root_signature = if is_xsdt { b"XSDT" } else { b"RSDT" };
	if !unsafe { has_signature(root, root_signature) }
	{
		return None;
	}
	let root_length = unsafe { read_u32(root, 4) } as usize;
	if !(ACPI_HEADER_LENGTH..=MAX_ACPI_TABLE_LENGTH).contains(&root_length) || !unsafe { checksum_is_valid(root, root_length) }
	{
		return None;
	}

	let entry_size = if is_xsdt { 8 } else { 4 };
	if (root_length - ACPI_HEADER_LENGTH) % entry_size != 0
	{
		return None;
	}
	for offset in (ACPI_HEADER_LENGTH..root_length).step_by(entry_size)
	{
		let table_address = if is_xsdt { unsafe { read_u64(root, offset) } } else { u64::from(unsafe { read_u32(root, offset) }) };
		let Ok(table_address) = usize::try_from(table_address)
		else
		{
			continue;
		};
		let table = table_address as *const u8;
		if unsafe { has_signature(table, b"HPET") }
		{
			return Some(table);
		}
	}
	None
}

unsafe fn has_signature(table: *const u8, signature: &[u8]) -> bool
{
	!table.is_null() && unsafe { slice::from_raw_parts(table, signature.len()) == signature }
}

unsafe fn checksum_is_valid(table: *const u8, length: usize) -> bool
{
	if table.is_null()
	{
		return false;
	}
	let mut checksum = 0u8;
	for offset in 0..length
	{
		checksum = checksum.wrapping_add(unsafe { table.add(offset).read() });
	}
	checksum == 0
}

unsafe fn read_u8(table: *const u8, offset: usize) -> u8
{
	unsafe { table.add(offset).read() }
}

unsafe fn read_u32(table: *const u8, offset: usize) -> u32
{
	unsafe { table.add(offset).cast::<u32>().read_unaligned() }
}

unsafe fn read_u64(table: *const u8, offset: usize) -> u64
{
	unsafe { table.add(offset).cast::<u64>().read_unaligned() }
}
